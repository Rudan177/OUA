use crate::logger;
use crate::state::{self, AppState};
use std::sync::Arc;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn unregister_all(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

pub fn register_hotkey(app: &AppHandle, state: &Arc<AppState>) {
    unregister_all(app);
    let cfg = state::config_snapshot(state);
    if !cfg.hotkey.enabled {
        logger::info("热键功能未启用，跳过注册");
        return;
    }
    let accelerator = cfg.hotkey.open_window.trim().to_string();
    if accelerator.is_empty() {
        logger::warn("热键配置为空，跳过注册");
        return;
    }
    let result = app.global_shortcut().on_shortcut(accelerator.as_str(), |app, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            crate::toggle_main_window(app);
        }
    });
    match result {
        Ok(_) => logger::info(&format!("全局热键已注册: {accelerator}")),
        Err(e) => logger::error(&format!("全局热键注册失败: {accelerator} ({e})")),
    }
}
