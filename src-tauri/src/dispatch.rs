use crate::app_service;
use crate::config;
use crate::folder;
use crate::http_server;
use crate::logger;
use crate::notification;
use crate::paths;
use crate::self_update;
use crate::state::{self, AppState};
use crate::update;
use crate::version_service;
use crate::zip;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

fn arg_str(args: &[Value], idx: usize) -> String {
    args.get(idx)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn arg_path(args: &[Value], idx: usize) -> String {
    match args.get(idx) {
        Some(Value::String(s)) => s.clone(),
        Some(v) if !v.is_null() => v.to_string(),
        _ => String::new(),
    }
}

fn normalize_path_arg(args: &[Value], idx: usize) -> String {
    config::normalize_dir_path(&arg_path(args, idx))
}

fn branch_of(cfg: &config::Config) -> String {
    config::get_branch(cfg)
}

/// 与 Electron 版 preload/IPC + accessServer 的 channel 一一对应。
pub fn dispatch(
    app: &AppHandle,
    state: &Arc<AppState>,
    channel: &str,
    args: &[Value],
) -> Result<Value, String> {
    match channel {
        // ---- 文件/文件夹 ----
        "check-folder-structure" => {
            let p = arg_path(args, 0);
            Ok(Value::String(folder::check_folder_structure(Path::new(&p)).to_string()))
        }
        "has-write-permission" => {
            let p = arg_path(args, 0);
            Ok(Value::Bool(folder::has_write_permission(Path::new(&p))))
        }
        "ensure-directory" => {
            let p = arg_path(args, 0);
            let ok = fs::create_dir_all(&p).is_ok();
            Ok(Value::Bool(ok))
        }
        "get-install-dir" => {
            let cfg = state::config_snapshot(state);
            Ok(match cfg.install_dir {
                Some(d) if !d.is_empty() => Value::String(d),
                _ => Value::Null,
            })
        }
        "set-install-dir" => {
            let p = arg_path(args, 0);
            if let Ok(mut cfg) = state.config.lock() {
                config::set_install_dir(&mut cfg, &p);
            }
            crate::tray::rebuild_tray(app, state);
            Ok(Value::Bool(true))
        }
        "get-install-dirs" => {
            let cfg = state::config_snapshot(state);
            let active = cfg.install_dir.clone().unwrap_or_default();
            let list: Vec<Value> = cfg
                .install_dirs
                .iter()
                .map(|entry| {
                    let exists = Path::new(&entry.path).exists();
                    let version = if exists {
                        version_service::get_local_version(&entry.path)
                    } else {
                        None
                    };
                    let structure = if exists {
                        folder::check_folder_structure(Path::new(&entry.path)).to_string()
                    } else {
                        "missing".to_string()
                    };
                    json!({
                        "path": entry.path,
                        "name": if entry.name.is_empty() { config::dir_display_name(&entry.path) } else { entry.name.clone() },
                        "branch": entry.branch,
                        "active": !active.is_empty() && entry.path == active,
                        "exists": exists,
                        "structure": structure,
                        "version": version,
                    })
                })
                .collect();
            Ok(Value::Array(list))
        }
        "switch-install-dir" => {
            let p = normalize_path_arg(args, 0);
            let branch = {
                let mut cfg = state.config.lock().map_err(|_| "配置状态异常".to_string())?;
                config::set_install_dir(&mut cfg, &p);
                let active = cfg.install_dir.clone().unwrap_or_default();
                cfg.install_dirs
                    .iter()
                    .find(|e| e.path == active)
                    .map(|e| e.branch.clone())
                    .unwrap_or_else(|| config::get_branch(&cfg))
            };
            crate::tray::rebuild_tray(app, state);
            Ok(Value::String(branch))
        }
        "remove-install-dir" => {
            let p = normalize_path_arg(args, 0);
            let active = {
                let mut cfg = state.config.lock().map_err(|_| "配置状态异常".to_string())?;
                let active = config::unregister_install_dir(&mut cfg, &p);
                drop(cfg);
                active
            };
            crate::tray::rebuild_tray(app, state);
            Ok(active.map(Value::String).unwrap_or(Value::Null))
        }
        "get-user-paths" => Ok(paths::user_paths()),

        // ---- 本地 ZIP 导入 ----
        "import-local-zip" => {
            let zip_path = arg_path(args, 0);
            let cfg = state::config_snapshot(state);
            let install_dir = cfg
                .install_dir
                .clone()
                .filter(|d| !d.is_empty())
                .ok_or_else(|| "未设置安装目录，请在设置中先选择安装目录".to_string())?;
            logger::info(&format!("开始本地导入: {zip_path} -> {install_dir}"));
            let app2 = app.clone();
            let state2 = state.clone();
            let res = zip::extract_and_validate_zip(
                Path::new(&zip_path),
                Path::new(&install_dir),
                |p, msg| http_server::emit_progress(&app2, &state2, "update-progress", p, msg),
            )?;
            Ok(Value::Bool(res))
        }

        // ---- 系统/诊断 ----
        "diagnose-git" => Ok(app_service::diagnose_temp_dir()),
        "app-reset" => {
            logger::info("开始恢复出厂设置...");
            app_service::clean_user_data();
            logger::info("恢复出厂设置完成，准备重启...");
            state.restarting.store(true, Ordering::Relaxed);
            crate::hotkey::unregister_all(app);
            let app2 = app.clone();
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(500));
                http_server::stop_http(None, &state2);
                app2.restart();
            });
            Ok(Value::Bool(true))
        }
        "app-restart" => {
            logger::info("开始完全关闭并重启应用...");
            state.restarting.store(true, Ordering::Relaxed);
            crate::hotkey::unregister_all(app);
            let app2 = app.clone();
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(150));
                http_server::stop_http(None, &state2);
                app2.restart();
            });
            Ok(Value::Bool(true))
        }
        "app-uninstall" => {
            logger::info("开始一键卸载...");
            let cfg = state::config_snapshot(state);
            app_service::remove_install_dir(&cfg);
            app_service::clean_user_data();
            logger::info("一键卸载完成，准备退出...");
            state.restarting.store(true, Ordering::Relaxed);
            state.quitting.store(true, Ordering::Relaxed);
            let app2 = app.clone();
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(500));
                http_server::stop_http(None, &state2);
                crate::hotkey::unregister_all(&app2);
                app2.exit(0);
            });
            Ok(Value::Bool(true))
        }
        "window-hide" => {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.hide();
            }
            Ok(Value::Bool(true))
        }

        // ---- 设置/配置 ----
        "get-proxy-config" => {
            let cfg = state::config_snapshot(state);
            serde_json::to_value(cfg.proxy).map_err(|e| e.to_string())
        }
        "set-proxy-config" => {
            if let Some(patch) = args.first() {
                if let Ok(mut cfg) = state.config.lock() {
                    config::apply_proxy_patch(&mut cfg, patch);
                }
            }
            Ok(Value::Bool(true))
        }
        "get-startup-config" => {
            let cfg = state::config_snapshot(state);
            serde_json::to_value(cfg.startup).map_err(|e| e.to_string())
        }
        "set-startup-config" => {
            let launch = args
                .first()
                .and_then(|v| v.get("launchOnBoot"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if let Some(patch) = args.first() {
                if let Ok(mut cfg) = state.config.lock() {
                    config::apply_startup(&mut cfg, patch);
                }
            }
            app_service::apply_autostart(launch);
            Ok(Value::Bool(true))
        }
        "get-hotkey-config" => {
            let cfg = state::config_snapshot(state);
            serde_json::to_value(cfg.hotkey).map_err(|e| e.to_string())
        }
        "set-hotkey-config" => {
            if let Some(patch) = args.first() {
                if let Ok(mut cfg) = state.config.lock() {
                    config::apply_hotkey(&mut cfg, patch);
                }
            }
            crate::hotkey::register_hotkey(app, state);
            Ok(Value::Bool(true))
        }
        "get-accessibility-config" => {
            let cfg = state::config_snapshot(state);
            Ok(cfg.accessibility.to_json())
        }
        "set-accessibility-config" => {
            if let Some(patch) = args.first() {
                if let Ok(mut cfg) = state.config.lock() {
                    config::apply_accessibility(&mut cfg, patch);
                }
            }
            let app2 = app.clone();
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(50));
                let cfg = state::config_snapshot(&state2);
                http_server::start_http(&app2, &state2, &cfg.accessibility);
            });
            Ok(Value::Bool(true))
        }
        "regenerate-accessibility-token" => {
            let mut guard = state.config.lock().map_err(|_| "配置状态异常".to_string())?;
            let result = config::regenerate_token(&mut guard);
            Ok(result)
        }
        "test-proxy" => {
            let mut cfg = state::config_snapshot(state);
            if let Some(v) = args.first() {
                if let Some(o) = v.as_object() {
                    if let Some(x) = o.get("autoConfigure").and_then(|x| x.as_bool()) {
                        cfg.proxy.auto_configure = x;
                    }
                    if let Some(x) = o.get("enabled").and_then(|x| x.as_bool()) {
                        cfg.proxy.enabled = x;
                    }
                    if let Some(x) = o.get("http").and_then(|x| x.as_str()) {
                        cfg.proxy.http = x.to_string();
                    }
                    if let Some(x) = o.get("https").and_then(|x| x.as_str()) {
                        cfg.proxy.https = x.to_string();
                    }
                }
            }
            let proxy = crate::network::get_system_proxy(&cfg);
            let url = "https://raw.githubusercontent.com/Rudan177/OOOInterface/LTS/main/Script/version.js";
            let start = std::time::Instant::now();
            match crate::network::http_get_text(url, 8, proxy.as_deref()) {
                Ok((status, _)) if status == 200 => Ok(json!({
                    "ok": true,
                    "latencyMs": start.elapsed().as_millis() as u64,
                    "message": format!("连接成功（{} ms）", start.elapsed().as_millis())
                })),
                Ok((status, _)) => Ok(json!({
                    "ok": false,
                    "message": format!("服务器返回 HTTP {status}")
                })),
                Err(e) => Ok(json!({
                    "ok": false,
                    "message": crate::network::format_error(&e)
                })),
            }
        }
        "open-install-dir" => {
            let cfg = state::config_snapshot(state);
            let dir = cfg
                .install_dir
                .filter(|d| !d.is_empty())
                .ok_or_else(|| "尚未设置安装目录".to_string())?;
            if !Path::new(&dir).exists() {
                return Err("安装目录不存在".to_string());
            }
            app_service::open_path(&dir)?;
            Ok(Value::Bool(true))
        }
        "open-config-dir" => {
            let dir = paths::storage_dir();
            let _ = fs::create_dir_all(&dir);
            app_service::open_path(&dir.to_string_lossy())?;
            Ok(Value::Bool(true))
        }
        "open-log-dir" => {
            let dir = paths::log_dir();
            let _ = fs::create_dir_all(&dir);
            app_service::open_path(&dir.to_string_lossy())?;
            Ok(Value::Bool(true))
        }
        "clear-temp-cache" => {
            for dir in [paths::temp_dir(), paths::cache_dir()] {
                if let Ok(rd) = fs::read_dir(&dir) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if p.is_dir() {
                            let _ = fs::remove_dir_all(&p);
                        } else {
                            let _ = fs::remove_file(&p);
                        }
                    }
                }
                let _ = fs::create_dir_all(&dir);
            }
            Ok(Value::Bool(true))
        }
        "get-lan-ip" => {
            let ip = (|| -> Option<String> {
                let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
                socket.connect("8.8.8.8:80").ok()?;
                let addr = socket.local_addr().ok()?;
                Some(addr.ip().to_string())
            })();
            Ok(ip.map(Value::String).unwrap_or(Value::Null))
        }

        // ---- 可访问性 ----
        "http-server-start" => {
            let cfg = if let Some(v) = args.first() {
                if v.is_object() {
                    // 使用传入配置，但保留已保存的 token
                    let mut c = state::config_snapshot(state).accessibility;
                    c.enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(c.enabled);
                    c.port = v.get("port").and_then(|x| x.as_u64()).map(|p| p as u16).unwrap_or(c.port);
                    c.allow_external = v
                        .get("allowExternal")
                        .and_then(|x| x.as_bool())
                        .unwrap_or(c.allow_external);
                    c
                } else {
                    state::config_snapshot(state).accessibility
                }
            } else {
                state::config_snapshot(state).accessibility
            };
            Ok(http_server::start_http(app, state, &cfg))
        }
        "http-server-stop" => {
            http_server::stop_http(Some(app), state);
            Ok(Value::Bool(true))
        }
        "http-server-status" => Ok(http_server::status_json(state)),

        // ---- 更新 ----
        "get-local-version" => {
            let dir = arg_path(args, 0);
            Ok(version_service::get_local_version(&dir)
                .map(Value::String)
                .unwrap_or(Value::Null))
        }
        "get-remote-version" => {
            let branch = arg_str(args, 0);
            let cfg = state::config_snapshot(state);
            Ok(version_service::get_remote_version(&cfg, &branch)
                .map(Value::String)
                .unwrap_or(Value::Null))
        }
        "compare-versions" => {
            let a = arg_str(args, 0);
            let b = arg_str(args, 1);
            Ok(json!(version_service::compare_local_with_remote(&a, &b)))
        }
        "get-branch" => {
            let cfg = state::config_snapshot(state);
            Ok(Value::String(branch_of(&cfg)))
        }
        "set-branch" => {
            let branch = arg_str(args, 0);
            if let Ok(mut cfg) = state.config.lock() {
                config::set_branch(&mut cfg, &branch);
            }
            crate::tray::rebuild_tray(app, state);
            Ok(Value::Bool(true))
        }
        "first-install" => {
            let target = arg_path(args, 0);
            let cfg = state::config_snapshot(state);
            let app2 = app.clone();
            let state2 = state.clone();
            let ok = update::first_install(&cfg, &target, &mut |p, msg| {
                http_server::emit_progress(&app2, &state2, "update-progress", p, msg);
            })?;
            Ok(Value::Bool(ok))
        }
        "force-overwrite" => {
            let target = arg_path(args, 0);
            let branch = arg_str(args, 1);
            let cfg = state::config_snapshot(state);
            let app2 = app.clone();
            let state2 = state.clone();
            let ok = update::force_overwrite(&cfg, &target, &branch, &mut |p, msg| {
                http_server::emit_progress(&app2, &state2, "update-progress", p, msg);
            })?;
            Ok(Value::Bool(ok))
        }
        "update-app" => {
            let target = arg_path(args, 0);
            let branch = arg_str(args, 1);
            let cfg = state::config_snapshot(state);
            let app2 = app.clone();
            let state2 = state.clone();
            let ok = update::update_app(&cfg, &target, &branch, &mut |p, msg| {
                http_server::emit_progress(&app2, &state2, "update-progress", p, msg);
            })?;
            Ok(Value::Bool(ok))
        }
        "switch-branch" => {
            let target = arg_path(args, 0);
            let branch = arg_str(args, 1);
            let cfg = state::config_snapshot(state);
            let app2 = app.clone();
            let state2 = state.clone();
            let ok = update::switch_branch(&cfg, &target, &branch, &mut |p, msg| {
                http_server::emit_progress(&app2, &state2, "update-progress", p, msg);
            })?;
            Ok(Value::Bool(ok))
        }

        // ---- 对话框 ----
        "select-folder" => {
            let picked = app
                .dialog()
                .file()
                .set_title("选择 OOOInterface 安装目录")
                .blocking_pick_folder();
            let path = picked.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().to_string());
            Ok(path.map(Value::String).unwrap_or(Value::Null))
        }
        "select-zip-file" => {
            let picked = app
                .dialog()
                .file()
                .set_title("选择 OOOInterface 压缩包")
                .add_filter("ZIP 文件", &["zip"])
                .blocking_pick_file();
            let path = picked.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().to_string());
            Ok(path.map(Value::String).unwrap_or(Value::Null))
        }
        "fetch-notifications" => {
            let cfg = state::config_snapshot(state);
            Ok(notification::fetch_notifications(&cfg))
        }

        // ---- 自更新 ----
        "self-update-check" => {
            let cfg = state::config_snapshot(state);
            Ok(self_update::check_update(&cfg))
        }
        "self-update-download" => {
            let app2 = app.clone();
            let state2 = state.clone();
            let mut guard = state.config.lock().map_err(|_| "配置状态异常".to_string())?;
            let result = self_update::download_update(&mut guard, |p, msg| {
                http_server::emit_progress(&app2, &state2, "self-update-progress", p, msg);
            })?;
            Ok(json!({
                "path": result.path,
                "type": result.kind,
                "portable": result.portable,
                "system": result.system
            }))
        }
        "self-update-open" => {
            let file_path = arg_path(args, 0);
            if file_path.is_empty() {
                return Ok(json!({ "ok": false, "message": "无效的文件路径" }));
            }
            match app_service::open_path(&file_path) {
                Ok(_) => {
                    logger::info(&format!("已打开更新文件: {file_path}"));
                    Ok(json!({ "ok": true }))
                }
                Err(e) => {
                    logger::error(&format!("打开更新文件失败: {e}"));
                    Ok(json!({ "ok": false, "message": e }))
                }
            }
        }
        "self-update-clear-pending" => {
            if let Ok(mut cfg) = state.config.lock() {
                cfg.self_update = None;
                cfg.pending_update = None;
                config::save_config(&cfg);
            }
            Ok(Value::Bool(true))
        }
        "self-update-open-and-relaunch" => {
            let file_path = arg_path(args, 0);
            if file_path.is_empty() {
                return Ok(json!({ "ok": false, "message": "无效的文件路径" }));
            }
            if !Path::new(&file_path).exists() {
                return Ok(json!({ "ok": false, "message": "安装包文件不存在" }));
            }
            if let Ok(mut cfg) = state.config.lock() {
                cfg.self_update = None;
                cfg.pending_update = None;
                config::save_config(&cfg);
            }
            logger::info(&format!("即将重启并打开安装包: {file_path}"));
            state.restarting.store(true, Ordering::Relaxed);
            let app2 = app.clone();
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(800));
                let _ = app_service::open_path(&file_path);
                thread::sleep(Duration::from_millis(250));
                http_server::stop_http(None, &state2);
                app2.restart();
            });
            Ok(json!({ "ok": true }))
        }

        // ---- 窗口生命周期 ----
        "frontend-ready" => {
            if !state.start_hidden.load(Ordering::Relaxed) {
                crate::show_main_window(app);
            }
            Ok(Value::Bool(true))
        }
        "open-external" => {
            let url = arg_str(args, 0);
            if !url.is_empty() {
                let _ = app_service::open_path(&url);
            }
            Ok(Value::Bool(true))
        }

        // ---- 导出配置与主题 ----
        "export-config-themes" => {
            let cfg = state::config_snapshot(state);
            let dir = cfg
                .install_dir
                .clone()
                .filter(|d| !d.is_empty())
                .ok_or_else(|| "尚未设置安装目录".to_string())?;
            let base = Path::new(&dir);
            if !base.exists() {
                return Err("安装目录不存在".to_string());
            }
            let downloads = paths::downloads_dir();
            fs::create_dir_all(&downloads).map_err(|e| format!("创建下载目录失败: {e}"))?;
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let dest = downloads.join(format!("OOOInterface-Config-{stamp}"));
            fs::create_dir_all(&dest).map_err(|e| format!("创建导出目录失败: {e}"))?;

            let mut exported: Vec<String> = Vec::new();
            let mut skipped: Vec<String> = Vec::new();

            // file/config.json（只导出配置文件，不触碰安装目录中的 file）
            let cfg_src = base.join("file").join("config.json");
            if cfg_src.is_file() {
                let out_dir = dest.join("file");
                fs::create_dir_all(&out_dir).map_err(|e| format!("创建导出目录失败: {e}"))?;
                fs::copy(&cfg_src, out_dir.join("config.json")).map_err(|e| format!("导出 file/config.json 失败: {e}"))?;
                exported.push("file/config.json".to_string());
            } else {
                skipped.push("file/config.json".to_string());
            }

            // main/Themes 整个目录
            let themes_src = base.join("main").join("Themes");
            if themes_src.is_dir() {
                let themes_dest = dest.join("main").join("Themes");
                zip::copy_directory(&themes_src, &themes_dest).map_err(|e| format!("导出 main/Themes 失败: {e}"))?;
                exported.push("main/Themes/".to_string());
            } else {
                skipped.push("main/Themes/".to_string());
            }

            if exported.is_empty() {
                let _ = fs::remove_dir_all(&dest);
                return Err("未找到可导出的 file/config.json 或 main/Themes".to_string());
            }
            logger::info(&format!("已导出配置与主题: {} -> {}", dir, dest.display()));
            Ok(json!({
                "path": dest.to_string_lossy(),
                "exported": exported,
                "skipped": skipped
            }))
        }
        "open-path" => {
            let p = arg_path(args, 0);
            app_service::open_path(&p)?;
            Ok(Value::Bool(true))
        }

        // ---- 应用信息 ----
        "get-app-config" => Ok(json!({
            "fullVersion": "0.9.7-BS161",
            "version": "0.9.7",
            "name": "OUA"
        })),

        other => Err(format!("未知接口: {other}")),
    }
}
