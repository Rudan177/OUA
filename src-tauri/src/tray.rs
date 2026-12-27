use crate::config;
use crate::logger;
use crate::state::{self, AppState};
use crate::paths;
use serde_json::json;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn create_tray(app: &AppHandle, state: &Arc<AppState>) {
    let cfg = state::config_snapshot(state);
    let lightweight = cfg.startup.lightweight_mode;

    let icon_bytes: &[u8] = include_bytes!("../icons/icon.png");
    let icon = match Image::from_bytes(icon_bytes) {
        Ok(i) => i,
        Err(e) => {
            logger::warn(&format!("托盘图标加载失败: {e}"));
            return;
        }
    };
    let menu = match build_menu(app, state, lightweight) {
        Ok(m) => m,
        Err(e) => {
            logger::warn(&format!("构建托盘菜单失败: {e}"));
            return;
        }
    };
    let state_for_menu = state.clone();
    let builder = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("OUA")
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref().to_string();
            let state = state_for_menu.clone();
            handle_menu_event(app, &state, &id);
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick { button, .. } = event {
                if button == MouseButton::Left {
                    crate::toggle_main_window(tray.app_handle());
                }
            } else if let TrayIconEvent::Click { button, button_state, .. } = event {
                // 某些 Linux 桌面环境只上报单击
                if !paths::is_windows() && button == MouseButton::Left && button_state == MouseButtonState::Up {
                    // 仅当未配置菜单左键弹出时由系统处理；这里不强行切换，避免与菜单冲突
                }
            }
        });
    match builder.build(app) {
        Ok(_) => logger::info("系统托盘已创建"),
        Err(e) => logger::warn(&format!("创建系统托盘失败: {e}")),
    }
}

fn build_menu(app: &AppHandle, state: &Arc<AppState>, lightweight: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let cfg = state::config_snapshot(state);
    if lightweight {
        let win = app.get_webview_window("main");
        let visible = win.as_ref().map(|w| w.is_visible().unwrap_or(false)).unwrap_or(false);
        let toggle = MenuItem::with_id(app, "show", if visible { "隐藏窗口" } else { "显示窗口" }, true, None::<&str>)?;
        let sep = PredefinedMenuItem::separator(app)?;
        let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
        return Menu::with_items(app, &[&toggle, &sep, &quit]);
    }
    let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let launch = CheckMenuItem::with_id(app, "launch", "开机自启", true, cfg.startup.launch_on_boot, None::<&str>)?;
    let tray = CheckMenuItem::with_id(app, "tray", "最小化到托盘", true, cfg.startup.minimize_to_tray, None::<&str>)?;
    let lightweight_item = Some(CheckMenuItem::with_id(app, "lightweight", "轻量模式", true, cfg.startup.lightweight_mode, None::<&str>)?);
    let hotkey = CheckMenuItem::with_id(app, "hotkey", "热键启动", true, cfg.hotkey.enabled, None::<&str>)?;
    let auto_update = CheckMenuItem::with_id(app, "autoupdate", "自动更新", true, cfg.startup.auto_update, None::<&str>)?;
    let branch = crate::config::get_branch(&cfg);
    let b_lts = CheckMenuItem::with_id(app, "branch:LTS", "长期支持版 (LTS)", true, branch == "LTS", None::<&str>)?;
    let b_main = CheckMenuItem::with_id(app, "branch:main", "正式版 (Release)", true, branch == "main", None::<&str>)?;
    let b_test = CheckMenuItem::with_id(app, "branch:test", "尝鲜版 (Beta)", true, branch == "test", None::<&str>)?;
    let b_local = CheckMenuItem::with_id(app, "branch:local", "本地模式 (Local)", true, branch == "local", None::<&str>)?;
    let branch_menu = Submenu::with_items(
        app,
        "切换通道",
        true,
        &[&b_lts, &b_main, &b_test, &b_local],
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

    let mut items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = vec![&show, &sep1, &launch, &tray];
    if let Some(ref l) = lightweight_item {
        items.push(l);
    }
    items.push(&hotkey);
    items.push(&auto_update);
    items.push(&branch_menu);
    items.push(&sep2);
    items.push(&quit);
    Menu::with_items(app, &items)
}

pub fn rebuild_tray(app: &AppHandle, state: &Arc<AppState>) {
    let cfg = state::config_snapshot(state);
    let lightweight = cfg.startup.lightweight_mode;
    if let Some(tray) = app.tray_by_id("main") {
        match build_menu(app, state, lightweight) {
            Ok(menu) => {
                let _ = tray.set_menu(Some(menu));
            }
            Err(e) => logger::warn(&format!("重建托盘菜单失败: {e}")),
        }
    } else {
        create_tray(app, state);
    }
}

fn handle_menu_event(app: &AppHandle, state: &Arc<AppState>, id: &str) {
    match id {
        "show" => {
            let cfg = state::config_snapshot(state);
            if cfg.startup.lightweight_mode {
                crate::toggle_main_window(app);
            } else {
                crate::show_main_window(app);
            }
        }
        "quit" => {
            crate::quit_app(app, state);
        }
        "branch:LTS" | "branch:main" | "branch:test" | "branch:local" => {
            let branch = id.trim_start_matches("branch:").to_string();
            if branch == "local" {
                if let Ok(mut cfg) = state.config.lock() {
                    config::set_branch(&mut cfg, "local");
                }
                rebuild_tray(app, state);
                let _ = app.emit("config-updated", json!({}));
            } else {
                crate::handle_switch_branch_from_tray(app, state, &branch);
            }
        }
        "launch" | "tray" | "lightweight" | "autoupdate" => {
            if let Ok(mut cfg) = state.config.lock() {
                match id {
                    "launch" => cfg.startup.launch_on_boot = !cfg.startup.launch_on_boot,
                    "tray" => cfg.startup.minimize_to_tray = !cfg.startup.minimize_to_tray,
                    "lightweight" => {
                        cfg.startup.lightweight_mode = !cfg.startup.lightweight_mode;
                        if cfg.startup.lightweight_mode {
                            cfg.startup.minimize_to_tray = true;
                        }
                    }
                    "autoupdate" => cfg.startup.auto_update = !cfg.startup.auto_update,
                    _ => {}
                }
                config::save_config(&cfg);
                crate::app_service::apply_autostart(cfg.startup.launch_on_boot);
            }
            logger::info(&format!("托盘切换配置: {id}"));
            rebuild_tray(app, state);
            let _ = app.emit("config-updated", json!({}));
        }
        "hotkey" => {
            let enabled = if let Ok(mut cfg) = state.config.lock() {
                cfg.hotkey.enabled = !cfg.hotkey.enabled;
                config::save_config(&cfg);
                cfg.hotkey.enabled
            } else {
                false
            };
            if enabled {
                crate::hotkey::register_hotkey(app, state);
            } else {
                crate::hotkey::unregister_all(app);
            }
            logger::info("托盘切换配置: hotkey");
            rebuild_tray(app, state);
            let _ = app.emit("config-updated", json!({}));
        }
        _ => {}
    }
}
