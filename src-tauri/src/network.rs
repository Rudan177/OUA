use crate::config::{Config, ProxyConfig};
use crate::logger;
use crate::paths;
use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};
use uuid::Uuid;

/// 使用系统 curl 进行 HTTPS 请求与下载：自动处理 TLS、重定向与代理隧道，
/// Windows 10+ 与各主流 Linux 发行版均自带 curl，避免把整套 TLS 栈塞进安装包。
fn find_curl() -> String {
    if let Ok(p) = std::env::var("OUAX_CURL") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    if cfg!(target_os = "windows") {
        "curl.exe".to_string()
    } else {
        "curl".to_string()
    }
}

/// 检测系统代理（环境变量优先；Windows 额外读取注册表）。
pub fn detect_system_proxy_url() -> Option<String> {
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        if let Ok(v) = std::env::var(key) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                logger::info(&format!("检测到系统环境变量代理: {v}"));
                return Some(normalize_proxy_url(&v));
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(server) = read_windows_registry_proxy() {
            let url = normalize_proxy_url(&normalize_win_proxy_server(&server));
            logger::info(&format!("从系统设置检测到代理: {url}"));
            return Some(url);
        }
    }
    None
}

fn normalize_proxy_url(url: &str) -> String {
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("socks") {
        url.to_string()
    } else {
        format!("http://{url}")
    }
}

#[cfg(target_os = "windows")]
fn read_windows_registry_proxy() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let reg_path = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let out = Command::new("reg")
        .args(["query", reg_path, "/v", "ProxyEnable"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut enabled = false;
    for token in text.split_whitespace() {
        if let Some(hex) = token.strip_prefix("0x") {
            if u32::from_str_radix(hex, 16).unwrap_or(0) == 1 {
                enabled = true;
            }
        }
    }
    if !enabled {
        logger::info("系统代理未启用 (ProxyEnable)");
        return None;
    }
    let out = Command::new("reg")
        .args(["query", reg_path, "/v", "ProxyServer"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains("ProxyServer") {
            let mut parts = line.split_whitespace();
            let _ = parts.next();
            let _ = parts.next();
            if let Some(rest) = parts.next() {
                let server: Vec<&str> = parts.collect();
                if !server.is_empty() {
                    return Some(format!("{rest} {}", server.join(" ")).trim().to_string());
                }
                return Some(rest.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn normalize_win_proxy_server(raw: &str) -> String {
    let mut proxy_url = raw.trim().to_string();
    if proxy_url.contains(';') {
        let parts: Vec<&str> = proxy_url.split(';').collect();
        if let Some(p) = parts.iter().find(|p| {
            let s = p.trim().to_lowercase();
            s.starts_with("http=") || s.starts_with("https=")
        }) {
            proxy_url = p.trim().to_string();
        } else if let Some(first) = parts.first() {
            proxy_url = first.trim().to_string();
        }
    }
    if let Some((_, rhs)) = proxy_url.split_once('=') {
        proxy_url = rhs.to_string();
    }
    proxy_url.trim().to_string()
}

/// 当前请求应使用的代理 URL。
pub fn get_system_proxy(cfg: &Config) -> Option<String> {
    let app: &ProxyConfig = &cfg.proxy;
    if app.auto_configure {
        logger::info("自动配置代理模式，检测系统代理...");
        return detect_system_proxy_url();
    }
    if app.enabled {
        logger::info("使用应用配置的代理");
        let p = if !app.https.trim().is_empty() {
            app.https.trim()
        } else {
            app.http.trim()
        };
        if p.is_empty() {
            return None;
        }
        return Some(normalize_proxy_url(p));
    }
    None
}

fn curl_proxy_args(cmd: &mut Command, proxy: Option<&str>) {
    if let Some(p) = proxy {
        if !p.is_empty() {
            cmd.args(["-x", p]);
        }
    }
}

fn base_curl_cmd() -> Command {
    let mut cmd = Command::new(find_curl());
    cmd.args(["-L", "--connect-timeout", "15", "--retry", "2", "--retry-delay", "1", "--retry-connrefused"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

fn friendly_curl_error(code: Option<i32>, stderr: &str, via_proxy: bool) -> String {
    if code == Some(28) {
        return "请求超时，请检查网络连接".to_string();
    }
    let lower = stderr.to_lowercase();
    if via_proxy && (lower.contains("failed to connect") || lower.contains("could not connect") || lower.contains("connection refused")) {
        return "代理连接错误: 无法连接到代理服务器".to_string();
    }
    if lower.contains("could not resolve host") || lower.contains("resolve") {
        return "无法解析域名。请检查网络连接或 DNS 设置。".to_string();
    }
    if lower.contains("connection refused") {
        return "ECONNREFUSED 连接被拒绝。请检查代理设置或防火墙配置。".to_string();
    }
    if lower.contains("timed out") {
        return "网络连接超时。请检查您的网络连接，或稍后重试。".to_string();
    }
    if lower.contains("proxy") {
        return format!("代理连接错误: {}", stderr.trim());
    }
    if lower.contains("ssl") || lower.contains("certificate") || lower.contains("tls") {
        return format!("SSL/TLS 连接错误。请检查网络环境或代理设置。 ({})", stderr.trim());
    }
    let msg = stderr
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if !msg.is_empty() {
        msg.to_string()
    } else {
        "网络请求失败".to_string()
    }
}

/// GET 文本内容，返回 (HTTP 状态码, 文本)。
pub fn http_get_text(url: &str, timeout_secs: u64, proxy: Option<&str>) -> Result<(u16, String), String> {
    let dir = paths::temp_dir();
    let _ = fs::create_dir_all(&dir);
    let tmp = dir.join(format!("ouax-http-{}.tmp", Uuid::new_v4().simple()));
    let mut cmd = base_curl_cmd();
    cmd.args(["-sS", "--max-time", &timeout_secs.to_string(), "-o"]);
    cmd.arg(&tmp);
    cmd.args(["-w", "%{http_code}"]);
    curl_proxy_args(&mut cmd, proxy);
    cmd.arg(url);
    let output = cmd.output().map_err(|e| format!("无法执行 curl: {e}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let status: u16 = String::from_utf8_lossy(&output.stdout).trim().parse().unwrap_or(0);
    if !output.status.success() && status == 0 {
        let _ = fs::remove_file(&tmp);
        return Err(friendly_curl_error(output.status.code(), &stderr, proxy.is_some()));
    }
    let body = fs::read_to_string(&tmp).unwrap_or_default();
    let _ = fs::remove_file(&tmp);
    if status == 0 {
        return Err(friendly_curl_error(output.status.code(), &stderr, proxy.is_some()));
    }
    Ok((status, body))
}

/// 下载文件到 target_path，并通过回调上报 0-100 进度。
pub fn download_file<F: FnMut(u64, Option<u64>)>(
    url: &str,
    target_path: &str,
    timeout_secs: u64,
    proxy: Option<&str>,
    mut on_progress: F,
) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(target_path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut cmd = base_curl_cmd();
    cmd.args([
        "-S",
        "--max-time",
        &timeout_secs.to_string(),
        "-o",
        target_path,
        "-w",
        "%{http_code}",
    ]);
    curl_proxy_args(&mut cmd, proxy);
    cmd.arg(url);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("无法执行 curl: {e}"))?;
    let mut stderr = child.stderr.take();
    let mut tail = String::new();
    let mut last_percent: i64 = -1;
    let mut error_lines = String::new();
    let mut buf = [0u8; 1024];
    if let Some(ref mut stream) = stderr {
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    tail.push_str(&text);
                    // 按 \r 或 \n 切分进度行，保留未完成的尾部
                    loop {
                        let split_at = tail.find(|c| c == '\r' || c == '\n');
                        let Some(idx) = split_at else { break };
                        let line: String = tail.drain(..=idx).collect();
                        let line = line.trim();
                        if line.is_empty() {
                            continue;
                        }
                        if line.starts_with("curl:") || line.to_lowercase().contains("error") {
                            error_lines.push_str(line);
                            error_lines.push('\n');
                            continue;
                        }
                        if let Some(first) = line.split_whitespace().next() {
                            if let Ok(p) = first.parse::<f64>() {
                                let p = p.round() as i64;
                                if (0..=100).contains(&p) && p != last_percent {
                                    last_percent = p;
                                    on_progress(p as u64, None);
                                }
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let status: u16 = String::from_utf8_lossy(&output.stdout).trim().parse().unwrap_or(0);
    if !output.status.success() {
        let _ = fs::remove_file(target_path);
        return Err(friendly_curl_error(output.status.code(), &error_lines, proxy.is_some()));
    }
    if status == 0 {
        let _ = fs::remove_file(target_path);
        return Err("网络请求失败".to_string());
    }
    if !(200..300).contains(&status) {
        let _ = fs::remove_file(target_path);
        return Err(format!("下载失败: HTTP {status}"));
    }
    Ok(())
}

/// 把常见网络错误翻译为与 Electron 版一致的用户提示。
pub fn format_error(message: &str) -> String {
    if message.contains("代理连接超时") {
        return "代理连接超时。请检查代理是否正常运行，或尝试关闭代理后重试。".to_string();
    }
    if message.contains("代理 TLS 握手失败") {
        return "代理 TLS 握手失败。代理可能不支持 HTTPS 隧道，请检查代理类型或尝试关闭代理。".to_string();
    }
    if message.contains("代理连接错误") {
        return "代理连接失败。请检查代理地址和端口是否正确，以及代理软件是否运行。".to_string();
    }
    if message.contains("代理服务器关闭了连接") {
        return "代理服务器关闭了连接。请检查代理是否支持 CONNECT 隧道。".to_string();
    }
    if message.contains("代理连接失败") {
        return "代理拒绝了连接请求。请检查代理设置是否正确，或尝试关闭代理后重试。".to_string();
    }
    if message.contains("Permission denied") || message.contains("权限") {
        return "没有权限访问该目录。请确保您对所选文件夹有写入权限，或以管理员身份运行程序。".to_string();
    }
    if message.contains("timeout") || message.contains("超时") || message.contains("timed out") {
        return "网络连接超时。请检查您的网络连接，或稍后重试。".to_string();
    }
    if message.contains("ENOTFOUND") || message.contains("getaddrinfo") || message.contains("resolve") {
        return "无法解析域名。请检查网络连接或 DNS 设置。".to_string();
    }
    if message.contains("ECONNREFUSED") || message.contains("refused") {
        return "连接被拒绝。请检查代理设置或防火墙配置。".to_string();
    }
    if message.contains("ECONNRESET") {
        return "网络连接被重置。请检查网络连接稳定性。".to_string();
    }
    if message.contains("HTTP 403") {
        return "访问被拒绝（403）。可能是 GitHub API 访问限制，请稍后重试。".to_string();
    }
    if message.contains("HTTP 404") {
        return "资源未找到（404）。请检查仓库地址和分支是否正确。".to_string();
    }
    if message.contains("HTTP 5") {
        return "GitHub 服务器错误。请稍后重试。".to_string();
    }
    if message.contains("SSL") || message.contains("TLS") || message.contains("certificate") {
        return "SSL/TLS 连接错误。请检查网络环境或代理设置。".to_string();
    }
    message.to_string()
}

