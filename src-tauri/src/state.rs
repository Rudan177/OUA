use crate::config::Config;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub struct HttpServerHandle {
    pub stop: Arc<AtomicBool>,
    pub port: u16,
    pub host: String,
    pub sse: Arc<Mutex<Vec<Sender<String>>>>,
}

pub struct AppState {
    pub config: Mutex<Config>,
    /// 是否由轻量模式/关闭按钮隐藏窗口驻留后台（Windows 轻量模式）
    pub http: Mutex<Option<HttpServerHandle>>,
    pub quitting: AtomicBool,
    pub restarting: AtomicBool,
    pub background_mode: AtomicBool,
    pub start_hidden: AtomicBool,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            config: Mutex::new(config),
            http: Mutex::new(None),
            quitting: AtomicBool::new(false),
            restarting: AtomicBool::new(false),
            background_mode: AtomicBool::new(false),
            start_hidden: AtomicBool::new(false),
        }
    }
}

pub fn config_snapshot(state: &Arc<AppState>) -> Config {
    state.config.lock().map(|c| c.clone()).unwrap_or_default()
}
