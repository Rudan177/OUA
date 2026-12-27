use crate::config;
use crate::dispatch;
use crate::logger;
use crate::paths;
use crate::state::{AppState, HttpServerHandle};
use crate::version::compare_version;
use crate::version_service;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub fn status_json(state: &AppState) -> Value {
    if let Ok(guard) = state.http.lock() {
        if let Some(h) = guard.as_ref() {
            return json!({
                "enabled": true,
                "port": h.port,
                "host": h.host
            });
        }
    }
    json!({ "enabled": false, "port": 8964, "host": "127.0.0.1" })
}

pub fn emit_status(app: &AppHandle, state: &Arc<AppState>) {
    let status = status_json(state);
    let _ = app.emit("http-server-status-change", status);
}

pub fn broadcast_sse(state: &Arc<AppState>, event: &str, data: &Value) {
    let payload = format!("event: {event}\ndata: {data}\n\n");
    if let Ok(guard) = state.http.lock() {
        if let Some(h) = guard.as_ref() {
            if let Ok(mut list) = h.sse.lock() {
                list.retain(|tx| tx.send(payload.clone()).is_ok());
            }
        }
    }
}

pub fn emit_progress(app: &AppHandle, state: &Arc<AppState>, channel: &str, percent: u32, message: &str) {
    let _ = app.emit(channel, json!({ "percent": percent, "message": message }));
    broadcast_sse(
        state,
        "progress",
        &json!({ "channel": channel, "percent": percent, "message": message }),
    );
}

pub fn stop_http(app: Option<&AppHandle>, state: &Arc<AppState>) {
    if let Ok(mut guard) = state.http.lock() {
        if let Some(h) = guard.take() {
            h.stop.store(true, Ordering::Relaxed);
            if let Ok(mut list) = h.sse.lock() {
                list.clear();
            }
        }
    }
    if let Some(app) = app {
        emit_status(app, state);
    }
}

pub fn start_http(app: &AppHandle, state: &Arc<AppState>, accessibility: &config::AccessibilityConfig) -> Value {
    // 先停旧服务
    if let Ok(mut guard) = state.http.lock() {
        if let Some(old) = guard.take() {
            old.stop.store(true, Ordering::Relaxed);
            if let Ok(mut list) = old.sse.lock() {
                list.clear();
            }
        }
    }
    if !accessibility.enabled {
        logger::info("可访问性：未启用，不启动 server");
        emit_status(app, state);
        return json!({ "ok": true });
    }
    let port = if accessibility.port == 0 { 8964 } else { accessibility.port };
    let host = if accessibility.allow_external { "0.0.0.0" } else { "127.0.0.1" };
    let addr = format!("{host}:{port}");
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            logger::error(&format!("可访问性：HTTP 服务启动失败: {e}"));
            emit_status(app, state);
            return json!({ "ok": false, "error": e.to_string() });
        }
    };
    if let Err(e) = listener.set_nonblocking(true) {
        logger::error(&format!("可访问性：设置非阻塞失败: {e}"));
        return json!({ "ok": false, "error": e.to_string() });
    }
    let stop = Arc::new(AtomicBool::new(false));
    let sse: Arc<Mutex<Vec<Sender<String>>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let mut guard = match state.http.lock() {
            Ok(g) => g,
            Err(_) => return json!({ "ok": false, "error": "state poisoned" }),
        };
        *guard = Some(HttpServerHandle {
            stop: stop.clone(),
            port,
            host: host.to_string(),
            sse: sse.clone(),
        });
    }
    logger::info(&format!("可访问性：HTTP API 服务已启动，端口={port}，host={host}"));
    emit_status(app, state);

    let app2 = app.clone();
    let state2 = state.clone();
    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let a = app2.clone();
                    let s = state2.clone();
                    let st = stop.clone();
                    let sx = sse.clone();
                    thread::spawn(move || {
                        let _ = handle_connection(a, s, stream, st, sx);
                    });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(40));
                }
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
        }
    });
    json!({ "ok": true, "port": port, "host": host })
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn cors_headers() -> String {
    "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nAccess-Control-Allow-Private-Network: true\r\n".to_string()
}

fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8], head_only: bool) {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n{}\r\n",
        status,
        reason(status),
        content_type,
        body.len(),
        cors_headers()
    );
    let _ = stream.write_all(head.as_bytes());
    if !head_only {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn respond_json(stream: &mut TcpStream, status: u16, value: &Value) {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    respond(stream, status, "application/json; charset=utf-8", &body, false);
}

fn respond_error(stream: &mut TcpStream, status: u16, message: &str) {
    respond_json(stream, status, &json!({ "ok": false, "error": message }));
}

fn mime_for(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&String::from_utf8_lossy(&bytes[i + 1..i + 3]), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 1024 * 1024 {
            return None;
        }
        match stream.read(&mut tmp) {
            Ok(0) => return None,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => return None,
        }
    }
    let header_text = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }
    let mut body = buf[header_end..].to_vec();
    if let Some(len) = headers.get("content-length").and_then(|v| v.parse::<usize>().ok()) {
        if len > 2 * 1024 * 1024 * 1024 {
            return None;
        }
        while body.len() < len {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&tmp[..n]),
                Err(_) => break,
            }
        }
        body.truncate(len);
    } else if headers
        .get("transfer-encoding")
        .map(|v| v.to_lowercase().contains("chunked"))
        .unwrap_or(false)
    {
        // 简单 chunked 解码（浏览器上传大文件时可能使用）
        let mut decoded = Vec::new();
        let mut rest = body;
        loop {
            let Some(pos) = find_subslice(&rest, b"\r\n") else { break };
            let size_str = String::from_utf8_lossy(&rest[..pos]).trim().to_string();
            let size = usize::from_str_radix(size_str.split(';').next().unwrap_or("0"), 16).unwrap_or(0);
            rest.drain(..pos + 2);
            if size == 0 {
                break;
            }
            while rest.len() < size + 2 {
                match stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => rest.extend_from_slice(&tmp[..n]),
                    Err(_) => break,
                }
            }
            let take = size.min(rest.len());
            decoded.extend_from_slice(&rest[..take]);
            rest.drain(..(size + 2).min(rest.len()));
        }
        body = decoded;
    }
    Some(Request { method, path, query, headers, body })
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(percent_decode(v.replace('+', " ").as_str()));
        }
    }
    None
}

fn is_authorized(req: &Request, stream: &TcpStream, state: &Arc<AppState>) -> bool {
    let is_local = stream
        .peer_addr()
        .map(|a| a.ip().is_loopback())
        .unwrap_or(false);
    if is_local {
        return true;
    }
    let cfg = state.config.lock().map(|c| c.accessibility.clone()).unwrap_or_default();
    let Some(token) = cfg.token else { return false };
    if token.is_empty() {
        return false;
    }
    if let Some(q) = query_param(&req.query, "token") {
        if q == token {
            return true;
        }
    }
    if let Some(auth) = req.headers.get("authorization") {
        if let Some(rest) = auth.strip_prefix("Bearer ") {
            if rest == token {
                return true;
            }
        }
    }
    false
}

fn formatted_now() -> String {
    let dur = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs();
    let days = secs / 86400;
    let rem = secs % 86400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y}/{m:02}/{d:02} {:02}:{:02}:{:02}", rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn branch_label(branch: &str) -> &str {
    match branch {
        "LTS" => "LTS",
        "main" => "Release",
        "test" => "Beta",
        "local" => "Local",
        other => other,
    }
}

fn handle_connection(
    app: AppHandle,
    state: Arc<AppState>,
    mut stream: TcpStream,
    stop: Arc<AtomicBool>,
    sse: Arc<Mutex<Vec<Sender<String>>>>,
) -> std::io::Result<()> {
    let Some(req) = read_request(&mut stream) else {
        return Ok(());
    };

    if req.method == "OPTIONS" {
        let head = format!("HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n{}\r\n", cors_headers());
        let _ = stream.write_all(head.as_bytes());
        return Ok(());
    }

    let pathname = req.path.as_str();
    if pathname.starts_with("/api/") {
        if !is_authorized(&req, &stream, &state) {
            respond_error(&mut stream, 401, "未授权：非本机访问需要携带访问令牌");
            return Ok(());
        }

        if pathname == "/api/events" {
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\nAccess-Control-Allow-Origin: *\r\n\r\n";
            stream.write_all(head.as_bytes())?;
            stream.write_all(format!("event: hello\ndata: {}\n\n", json!({"ok": true})).as_bytes())?;
            let _ = stream.flush();
            let (tx, rx) = mpsc::channel::<String>();
            if let Ok(mut list) = sse.lock() {
                list.push(tx);
            }
            let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
            loop {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                match rx.recv_timeout(Duration::from_millis(500)) {
                    Ok(payload) => {
                        if stream.write_all(payload.as_bytes()).is_err() {
                            break;
                        }
                        let _ = stream.flush();
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        // 检测客户端是否断开（读取返回 0 视为关闭）
                        let mut probe = [0u8; 1];
                        let _ = stream.set_nonblocking(true);
                        match stream.read(&mut probe) {
                            Ok(0) => break,
                            Ok(_) => {}
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                            Err(_) => break,
                        }
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.write_all(b": ping\n\n");
                        if stream.flush().is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            return Ok(());
        }

        if pathname == "/api/upload" && req.method == "POST" {
            let mut file_name = query_param(&req.query, "filename").unwrap_or_else(|| format!("upload-{}", uuid::Uuid::new_v4().simple()));
            file_name = file_name
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(&file_name)
                .chars()
                .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
                .collect();
            if file_name.is_empty() {
                file_name = format!("upload-{}", uuid::Uuid::new_v4().simple());
            }
            let temp_dir = paths::temp_dir();
            let _ = fs::create_dir_all(&temp_dir);
            let target = temp_dir.join(&file_name);
            match fs::write(&target, &req.body) {
                Ok(_) => respond_json(&mut stream, 200, &json!({ "ok": true, "path": target.to_string_lossy() })),
                Err(_) => respond_error(&mut stream, 500, "文件写入失败"),
            }
            return Ok(());
        }

        if pathname == "/api/interface/check-update" {
            let (enabled, interface_access) = state
                .config
                .lock()
                .map(|c| (c.accessibility.enabled, c.accessibility.interface_access))
                .unwrap_or((false, false));
            if !(enabled && interface_access) {
                respond_error(&mut stream, 403, "连接失败，请尝试启动升级工具或打开外部访问接口。");
                return Ok(());
            }
            let cfg = crate::state::config_snapshot(&state);
            let branch = config::get_branch(&cfg);
            let install_dir = cfg.install_dir.clone();
            let local = install_dir
                .as_deref()
                .filter(|d| !d.is_empty())
                .and_then(version_service::get_local_version);
            let mut remote: Option<String> = None;
            let mut has_update = false;
            let mut is_newer = false;
            if let Some(dir) = install_dir.as_deref() {
                if !dir.is_empty() && branch != "local" {
                    remote = version_service::get_remote_version(&cfg, &branch);
                    if let (Some(l), Some(r)) = (&local, &remote) {
                        let cmp = compare_version(l, r);
                        has_update = cmp < 0;
                        is_newer = cmp > 0;
                    }
                }
            }
            let data = json!({
                "installDir": install_dir,
                "branch": branch,
                "branchLabel": branch_label(&branch),
                "localVersion": local,
                "remoteVersion": remote,
                "updateTime": formatted_now(),
                "dataSource": "OOOInterface 易升",
                "hasUpdate": has_update,
                "isNewer": is_newer,
                "localMode": branch == "local"
            });
            respond_json(&mut stream, 200, &json!({ "ok": true, "data": data }));
            return Ok(());
        }

        if pathname == "/api/interface/update" && req.method == "POST" {
            let (enabled, interface_access) = state
                .config
                .lock()
                .map(|c| (c.accessibility.enabled, c.accessibility.interface_access))
                .unwrap_or((false, false));
            if !(enabled && interface_access) {
                respond_error(&mut stream, 403, "连接失败，请尝试启动升级工具或打开外部访问接口。");
                return Ok(());
            }
            let cfg = crate::state::config_snapshot(&state);
            let branch = config::get_branch(&cfg);
            let install_dir = cfg.install_dir.clone().filter(|d| !d.is_empty());
            if install_dir.is_none() || branch == "local" {
                respond_error(&mut stream, 500, "升级工具配置错误，请尝试重新配置升级工具或打开外部访问接口。");
                return Ok(());
            }
            let dir = install_dir.unwrap();
            let app2 = app.clone();
            let state2 = state.clone();
            let result = crate::update::update_app(&cfg, &dir, &branch, &mut |p, msg| {
                emit_progress(&app2, &state2, "update-progress", p, msg);
            });
            match result {
                Ok(_) => respond_json(&mut stream, 200, &json!({ "ok": true, "data": true })),
                Err(e) => respond_error(&mut stream, 500, &e),
            }
            return Ok(());
        }

        if pathname == "/api/daemon/wake" && req.method == "POST" {
            respond_json(&mut stream, 200, &json!({ "ok": true }));
            crate::show_main_window(&app);
            return Ok(());
        }
        if pathname == "/api/daemon/exit" && req.method == "POST" {
            respond_json(&mut stream, 200, &json!({ "ok": true }));
            let app2 = app.clone();
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(100));
                crate::quit_app(&app2, &state2);
            });
            return Ok(());
        }

        if let Some(channel) = pathname.strip_prefix("/api/invoke/") {
            if req.method != "POST" {
                respond_error(&mut stream, 405, "Method Not Allowed");
                return Ok(());
            }
            let valid = !channel.is_empty()
                && channel.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if !valid {
                respond_error(&mut stream, 404, "Not Found");
                return Ok(());
            }
            let body: Value = if req.body.is_empty() {
                json!({})
            } else {
                match serde_json::from_slice(&req.body) {
                    Ok(v) => v,
                    Err(_) => {
                        respond_error(&mut stream, 400, "无效的 JSON 请求体");
                        return Ok(());
                    }
                }
            };
            let args: Vec<Value> = body
                .get("args")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            match dispatch::dispatch(&app, &state, channel, &args) {
                Ok(data) => {
                    let data = if data.is_null() { Value::Null } else { data };
                    respond_json(&mut stream, 200, &json!({ "ok": true, "data": data }));
                }
                Err(e) => {
                    logger::error(&format!("[可访问性] {channel} 调用失败: {e}"));
                    respond_error(&mut stream, 500, &e);
                }
            }
            return Ok(());
        }

        respond_error(&mut stream, 404, "Not Found");
        return Ok(());
    }

    // 静态文件
    if req.method == "GET" || req.method == "HEAD" {
        let head_only = req.method == "HEAD";
        let decoded = percent_decode(pathname);
        if decoded.contains("..") {
            respond_error(&mut stream, 403, "Forbidden");
            return Ok(());
        }
        let rel = if decoded == "/" || decoded.is_empty() {
            "index.html".to_string()
        } else {
            decoded.trim_start_matches('/').to_string()
        };
        let resolver = app.asset_resolver();
        let asset = resolver
            .get(rel.clone())
            .or_else(|| resolver.get(format!("/{rel}")));
        if let Some(asset) = asset {
            let mime = if asset.mime_type.is_empty() {
                mime_for(&rel).to_string()
            } else {
                asset.mime_type.clone()
            };
            respond(&mut stream, 200, &mime, asset.bytes(), head_only);
            return Ok(());
        }
        // 开发环境兜底：从 dist/ 读取
        let disk = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("dist").join(&rel);
        if disk.is_file() {
            if let Ok(bytes) = fs::read(&disk) {
                respond(&mut stream, 200, mime_for(&rel), &bytes, head_only);
                return Ok(());
            }
        }
        respond_error(&mut stream, 404, "Not Found");
        return Ok(());
    }

    respond_error(&mut stream, 405, "Method Not Allowed");
    Ok(())
}
