mod app_service;
mod cli;
mod config;
mod dispatch;
mod folder;
mod http_server;
mod hotkey;
mod logger;
mod network;
mod notification;
mod paths;
mod self_update;
mod state;
mod tray;
mod update;
mod version;
mod version_service;
mod zip;

use serde_json::Value;
use state::AppState;
use std::fs;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

#[tauri::command]
async fn api_call(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    channel: String,
    args: Option<Vec<Value>>,
) -> Result<Value, String> {
    let app2 = app.clone();
    let state2 = state.inner().clone();
    let args = args.unwrap_or_default();
    match tauri::async_runtime::spawn_blocking(move || dispatch::dispatch(&app2, &state2, &channel, &args)).await {
        Ok(res) => res,
        Err(e) => Err(format!("后台任务执行失败: {e}")),
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn toggle_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(false);
        let minimized = win.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
}

pub fn quit_app(app: &AppHandle, state: &Arc<AppState>) {
    state.quitting.store(true, Ordering::Relaxed);
    hotkey::unregister_all(app);
    http_server::stop_http(None, state);
    logger::info("应用退出");
    app.exit(0);
}

fn write_branch_progress(percent: i64, message: &str, branch: &str) {
    let dir = paths::storage_dir();
    let _ = fs::create_dir_all(&dir);
    let file = dir.join("branch-switch-progress.json");
    let payload = serde_json::json!({ "percent": percent, "message": message, "branch": branch });
    let _ = fs::write(file, serde_json::to_string(&payload).unwrap_or_default());
}

pub fn handle_switch_branch_from_tray(app: &AppHandle, state: &Arc<AppState>, target_branch: &str) {
    show_main_window(app);
    let app2 = app.clone();
    let state2 = state.clone();
    let branch = target_branch.to_string();
    thread::spawn(move || {
        let cfg = state::config_snapshot(&state2);
        let Some(install_dir) = cfg.install_dir.clone().filter(|d| !d.is_empty()) else {
            write_branch_progress(0, "未设置安装目录，请先在主界面选择", &branch);
            return;
        };
        if config::get_branch(&cfg) == "local" {
            write_branch_progress(0, "当前是本地模式，请先切换到远程模式", &branch);
            return;
        }
        write_branch_progress(0, "正在切换通道...", &branch);
        if let Ok(mut guard) = state2.config.lock() {
            config::set_branch(&mut guard, &branch);
        }
        let snapshot = state::config_snapshot(&state2);
        let result = update::switch_branch(&snapshot, &install_dir, &branch, &mut |p, msg| {
            write_branch_progress(p as i64, msg, &branch);
            http_server::emit_progress(&app2, &state2, "update-progress", p, msg);
        });
        match result {
            Ok(_) => {
                write_branch_progress(100, "切换完成", &branch);
                logger::info(&format!("托盘切换分支完成: {branch}"));
                let _ = app2.emit("tray-branch-switched", branch);
            }
            Err(e) => {
                logger::error(&format!("托盘切换分支失败: {e}"));
                write_branch_progress(-1, &format!("切换失败: {e}"), &branch);
            }
        }
    });
}

fn handle_second_instance(app: &AppHandle, argv: &[String]) {
    logger::info(&format!("second-instance argv: {}", serde_json::to_string(argv).unwrap_or_default()));
    let state = app.state::<Arc<AppState>>().inner().clone();
    if argv.iter().any(|a| a == "--quit") {
        logger::info("收到 --quit 请求，退出应用");
        quit_app(app, &state);
        return;
    }
    if argv.iter().any(|a| a == "--toggle") {
        toggle_main_window(app);
        return;
    }
    if let Some(idx) = argv.iter().position(|a| a == "--switch-branch") {
        if let Some(branch) = argv.get(idx + 1) {
            logger::info(&format!("收到托盘切换分支请求: {branch}"));
            handle_switch_branch_from_tray(app, &state, branch);
            return;
        }
    }
    show_main_window(app);
}

fn apply_external_config_change(app: &AppHandle, state: &Arc<AppState>) {
    // 可访问性：启停状态、端口或监听范围变化时重启 HTTP 服务
    let cfg = state::config_snapshot(state);
    let status = http_server::status_json(state);
    let want_host = if cfg.accessibility.allow_external { "0.0.0.0" } else { "127.0.0.1" };
    let enabled = status.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    let cur_port = status.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
    let cur_host = status.get("host").and_then(|v| v.as_str()).unwrap_or("");
    let need_restart = cfg.accessibility.enabled != enabled
        || (cfg.accessibility.enabled
            && (cur_port != cfg.accessibility.port || cur_host != want_host));
    if need_restart {
        if cfg.accessibility.enabled {
            http_server::start_http(app, state, &cfg.accessibility);
        } else {
            http_server::stop_http(Some(app), state);
        }
    }
    // 开机自启
    app_service::apply_autostart(cfg.startup.launch_on_boot);
    // 热键
    hotkey::register_hotkey(app, state);
}

fn start_config_watcher(app: AppHandle, state: Arc<AppState>) {
    thread::spawn(move || {
        let config_path = paths::config_file();
        let mut last_mtime: Option<SystemTime> = fs::metadata(&config_path).and_then(|m| m.modified()).ok();
        let mut last_notify = SystemTime::UNIX_EPOCH;
        logger::info(&format!("已监听配置文件变更: {}", config_path.display()));
        loop {
            thread::sleep(Duration::from_millis(800));
            let Ok(meta) = fs::metadata(&config_path) else { continue };
            let Ok(mtime) = meta.modified() else { continue };
            if Some(mtime) == last_mtime {
                continue;
            }
            last_mtime = Some(mtime);
            if let Ok(elapsed) = mtime.duration_since(last_notify) {
                if elapsed < Duration::from_millis(500) {
                    continue;
                }
            }
            last_notify = SystemTime::now();
            let new_cfg = config::load_config_from_disk();
            if let Ok(mut guard) = state.config.lock() {
                *guard = new_cfg;
            }
            apply_external_config_change(&app, &state);
            tray::rebuild_tray(&app, &state);
            logger::info("配置文件已变更，重载并广播刷新");
            let _ = app.emit("config-updated", serde_json::json!({}));
        }
    });
}

fn check_and_auto_update(app: AppHandle, state: Arc<AppState>) {
    let cfg = state::config_snapshot(&state);
    let Some(install_dir) = cfg.install_dir.clone().filter(|d| !d.is_empty()) else {
        logger::info("自动更新跳过：未设置安装目录");
        return;
    };
    if !std::path::Path::new(&install_dir).exists() {
        logger::info("自动更新跳过：未设置安装目录");
        return;
    }
    let Some(local) = version_service::get_local_version(&install_dir) else {
        logger::info("自动更新跳过：无法读取本地版本");
        return;
    };
    let branch = config::get_branch(&cfg);
    let Some(remote) = version_service::get_remote_version(&cfg, &branch) else {
        logger::info("自动更新跳过：无法获取远程版本");
        return;
    };
    if version_service::compare_local_with_remote(&local, &remote) >= 0 {
        logger::info(&format!("自动更新跳过：当前已是最新版本 ({local})"));
        return;
    }
    logger::info(&format!("自动更新：发现新版本 {remote}，当前版本 {local}，开始自动更新..."));
    let result = update::update_app(&cfg, &install_dir, &branch, &mut |p, msg| {
        logger::info(&format!("自动更新进度: {p}% - {msg}"));
    });
    match result {
        Ok(_) => {
            logger::info("自动更新完成，准备重启应用...");
            let state2 = state.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                http_server::stop_http(None, &state2);
                app.restart();
            });
        }
        Err(e) => logger::error(&format!("自动更新失败: {e}")),
    }
}

pub fn run() {
    let argv: Vec<String> = std::env::args().collect();

    // CLI 模式：不创建窗口/托盘/HTTP 服务，执行完立即退出
    if let Some(code) = cli::run_if_cli(&argv) {
        std::process::exit(code);
    }

    logger::init_logger(&paths::log_dir());
    if argv.iter().any(|a| a == "--quit") {
        std::process::exit(0);
    }

    let cfg = config::load_config_from_disk();
    let silent_mode = argv.iter().any(|a| a == "--silent")
        && cfg.startup.launch_on_boot
        && cfg.startup.minimize_to_tray;
    let state = Arc::new(AppState::new(cfg.clone()));
    state.start_hidden.store(silent_mode, Ordering::Relaxed);
    state.background_mode.store(silent_mode, Ordering::Relaxed);

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            handle_second_instance(app, &argv);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![api_call])
        .setup(move |app| {
            let handle = app.handle().clone();
            let state = app.state::<Arc<AppState>>().inner().clone();
            let cfg = state::config_snapshot(&state);
            logger::info("应用启动");

            // 启动时自动打开已下载的待安装更新包
            if let Some(pending) = cfg.pending_update.as_ref() {
                if std::path::Path::new(&pending.path).exists() {
                    logger::info(&format!("检测到待安装更新包，即将打开: {}", pending.path));
                    let path = pending.path.clone();
                    let app2 = handle.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(500));
                        let _ = app_service::open_path(&path);
                        thread::sleep(Duration::from_millis(500));
                        app2.exit(0);
                    });
                    return Ok(());
                }
            }

            // 清理上次托盘切换分支的进度残留
            let progress_file = paths::storage_dir().join("branch-switch-progress.json");
            if progress_file.exists() {
                let _ = fs::remove_file(progress_file);
            }

            // 临时目录
            let _ = fs::create_dir_all(paths::temp_dir());

            // 托盘
            tray::create_tray(&handle, &state);

            // 全局热键
            hotkey::register_hotkey(&handle, &state);

            // 启动可访问性 HTTP 服务（重试覆盖端口释放窗口）
            if cfg.accessibility.enabled {
                let a = handle.clone();
                let s = state.clone();
                let ac = cfg.accessibility.clone();
                thread::spawn(move || {
                    for _ in 0..8 {
                        let res = http_server::start_http(&a, &s, &ac);
                        if res.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(400));
                    }
                });
            }

            // 监听外部配置变更（CLI / 托盘 / 其他进程改写 config.json）
            start_config_watcher(handle.clone(), state.clone());

            // 自动更新检查
            if cfg.startup.auto_update && config::get_branch(&cfg) != "local" {
                let a = handle.clone();
                let s = state.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(3000));
                    check_and_auto_update(a, s);
                });
            } else if cfg.startup.auto_update {
                logger::info("自动更新跳过：当前为本地导入模式");
            }

            // 正常启动时显示窗口（前端就绪后会立刻调用 frontend-ready；这里兜底）
            if !silent_mode {
                let a = handle.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(1500));
                    let state = a.state::<Arc<AppState>>().inner().clone();
                    if !state.start_hidden.load(Ordering::Relaxed) {
                        // 只在窗口仍未显示时显示
                        if let Some(win) = a.get_webview_window("main") {
                            if !win.is_visible().unwrap_or(false) {
                                show_main_window(&a);
                            }
                        }
                    }
                });
            } else {
                logger::info("静默启动：窗口保持隐藏");
                // 静默启动 + 轻量模式（Windows）：进入后台常驻
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Arc<AppState>>().inner().clone();
                if state.quitting.load(Ordering::Relaxed) || state.restarting.load(Ordering::Relaxed) {
                    return;
                }
                let cfg = state::config_snapshot(&state);
                if cfg.startup.lightweight_mode {
                    api.prevent_close();
                    let _ = window.hide();
                    state.background_mode.store(true, Ordering::Relaxed);
                    tray::rebuild_tray(window.app_handle(), &state);
                    logger::info("轻量模式：关闭窗口，后台常驻");
                } else if cfg.startup.minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                    logger::info("最小化到托盘：隐藏窗口");
                }
            }
        });

    let app = builder.build(tauri::generate_context!()).expect("启动 OUA 失败");
    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let state = app_handle.state::<Arc<AppState>>().inner().clone();
            hotkey::unregister_all(app_handle);
            http_server::stop_http(None, &state);
            logger::info("应用退出");
        }
    });
}
