use crate::logger;
use crate::paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::thread;
use std::time::Duration;
use uuid::Uuid;

pub const DEFAULT_BRANCH: &str = "LTS";
pub const DEFAULT_HOTKEY: &str = "Ctrl+Shift+O";
pub const DEFAULT_PORT: u16 = 8964;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyConfig {
    pub auto_configure: bool,
    pub enabled: bool,
    pub http: String,
    pub https: String,
}
impl Default for ProxyConfig {
    fn default() -> Self {
        Self { auto_configure: true, enabled: false, http: String::new(), https: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct StartupConfig {
    pub launch_on_boot: bool,
    pub minimize_to_tray: bool,
    pub auto_update: bool,
    pub lightweight_mode: bool,
}
impl Default for StartupConfig {
    fn default() -> Self {
        Self { launch_on_boot: false, minimize_to_tray: false, auto_update: false, lightweight_mode: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct HotkeyConfig {
    pub enabled: bool,
    pub open_window: String,
}
impl Default for HotkeyConfig {
    fn default() -> Self {
        Self { enabled: false, open_window: DEFAULT_HOTKEY.to_string() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct AccessibilityConfig {
    pub enabled: bool,
    pub port: u16,
    pub allow_external: bool,
    pub token: Option<String>,
    pub interface_access: bool,
}
impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self { enabled: false, port: DEFAULT_PORT, allow_external: false, token: None, interface_access: false }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SelfUpdateInfo {
    pub version: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PendingUpdate {
    pub path: String,
}

/// 一个受管理的 OOOInterface 安装目录（多版本管理）。
/// 每个安装目录独立记录自己所在的版本分支。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct InstallEntry {
    pub path: String,
    pub name: String,
    pub branch: String,
}
impl Default for InstallEntry {
    fn default() -> Self {
        Self { path: String::new(), name: String::new(), branch: DEFAULT_BRANCH.to_string() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub install_dir: Option<String>,
    /// 已管理的多个安装目录；install_dir 指向其中当前激活的一个
    pub install_dirs: Vec<InstallEntry>,
    pub branch: String,
    pub cloud_branch: String,
    pub is_first_run: bool,
    pub theme: String,
    pub proxy: ProxyConfig,
    pub startup: StartupConfig,
    pub hotkey: HotkeyConfig,
    pub accessibility: AccessibilityConfig,
    pub self_update: Option<SelfUpdateInfo>,
    pub pending_update: Option<PendingUpdate>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            install_dir: None,
            install_dirs: Vec::new(),
            branch: DEFAULT_BRANCH.to_string(),
            cloud_branch: DEFAULT_BRANCH.to_string(),
            is_first_run: true,
            theme: "system".to_string(),
            proxy: ProxyConfig::default(),
            startup: StartupConfig::default(),
            hotkey: HotkeyConfig::default(),
            accessibility: AccessibilityConfig::default(),
            self_update: None,
            pending_update: None,
        }
    }
}

impl AccessibilityConfig {
    /// 返回与 JS 版一致的 JSON 结构（始终包含 token 字段，哪怕为 null）。
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "enabled": self.enabled,
            "port": self.port,
            "allowExternal": self.allow_external,
            "token": self.token,
            "interfaceAccess": self.interface_access,
        })
    }
}

pub fn generate_token() -> String {
    Uuid::new_v4().simple().to_string()
}

pub fn save_config(config: &Config) {
    let path = paths::config_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let content = serde_json::to_string_pretty(config).unwrap_or_else(|_| "{}".to_string());
    let mut last_err: Option<std::io::Error> = None;
    for attempt in 0..8 {
        if attempt > 0 {
            let delay = (1u64 << (attempt - 1)) * 100;
            thread::sleep(Duration::from_millis(delay));
        }
        if path.exists() {
            clear_readonly(&path);
        }
        match fs::write(&path, content.as_bytes()) {
            Ok(_) => {
                logger::info("配置已保存");
                return;
            }
            Err(e) => {
                let retryable = matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
                );
                last_err = Some(e);
                if !retryable {
                    break;
                }
            }
        }
    }
    if let Some(e) = last_err {
        logger::error(&format!("保存配置失败: {e}"));
    }
}

fn clear_readonly(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o666));
    }
    #[cfg(windows)]
    {
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = fs::set_permissions(path, perms);
            }
        }
    }
}

/// 读取配置文件；缺失或损坏时回退默认配置并写回。保持与 configService.loadConfig 一致。
pub fn load_config_from_disk() -> Config {
    let path = paths::config_file();
    let mut cfg = if path.exists() {
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(c) => {
                    logger::info("配置加载成功");
                    c
                }
                Err(e) => {
                    logger::error(&format!("配置加载失败: {e}"));
                    Config::default()
                }
            },
            Err(e) => {
                logger::error(&format!("配置加载失败: {e}"));
                Config::default()
            }
        }
    } else {
        Config::default()
    };
    let changed = normalize_config(&mut cfg);
    if changed || !path.exists() {
        save_config(&cfg);
    }
    cfg
}

fn normalize_config(cfg: &mut Config) -> bool {
    let mut changed = false;
    if cfg.cloud_branch.is_empty() {
        cfg.cloud_branch = if !cfg.branch.is_empty() && cfg.branch != "local" {
            cfg.branch.clone()
        } else {
            DEFAULT_BRANCH.to_string()
        };
        changed = true;
    }
    if cfg.branch.is_empty() {
        cfg.branch = DEFAULT_BRANCH.to_string();
        changed = true;
    }
    // 多版本管理迁移：清理空路径/重复项，补齐名称与分支；
    // 旧配置只有 install_dir 时自动登记为第一个受管理目录。
    let active_dir = cfg.install_dir.clone().filter(|d| !d.is_empty());
    let mut deduped: Vec<InstallEntry> = Vec::with_capacity(cfg.install_dirs.len());
    for mut entry in cfg.install_dirs.drain(..) {
        entry.path = normalize_dir_path(&entry.path);
        if entry.path.is_empty() || deduped.iter().any(|e| e.path == entry.path) {
            changed = true;
            continue;
        }
        if entry.name.trim().is_empty() {
            entry.name = dir_display_name(&entry.path);
            changed = true;
        }
        if entry.branch.trim().is_empty() {
            entry.branch = if active_dir.as_deref() == Some(entry.path.as_str()) {
                cfg.branch.clone()
            } else {
                DEFAULT_BRANCH.to_string()
            };
            changed = true;
        }
        deduped.push(entry);
    }
    cfg.install_dirs = deduped;
    if let Some(dir) = active_dir {
        let dir = normalize_dir_path(&dir);
        if cfg.install_dir.as_deref() != Some(dir.as_str()) {
            cfg.install_dir = Some(dir.clone());
            changed = true;
        }
        if let Some(entry) = cfg.install_dirs.iter_mut().find(|e| e.path == dir) {
            // 当前激活目录的分支始终与全局 branch 保持一致
            if entry.branch != cfg.branch {
                entry.branch = cfg.branch.clone();
                changed = true;
            }
        } else {
            let name = dir_display_name(&dir);
            cfg.install_dirs.push(InstallEntry { path: dir, name, branch: cfg.branch.clone() });
            changed = true;
        }
    } else if !cfg.install_dirs.is_empty() {
        // 有受管理目录但没有激活项时，默认激活第一个并恢复其分支
        let first = cfg.install_dirs[0].clone();
        cfg.install_dir = Some(first.path);
        if !first.branch.is_empty() {
            cfg.branch = first.branch.clone();
            if cfg.branch != "local" {
                cfg.cloud_branch = cfg.branch.clone();
            }
        }
        changed = true;
    }
    if cfg.accessibility.enabled && cfg.accessibility.token.as_deref().unwrap_or("").is_empty() {
        cfg.accessibility.token = Some(generate_token());
        changed = true;
    }
    if cfg.accessibility.port == 0 {
        cfg.accessibility.port = DEFAULT_PORT;
        changed = true;
    }
    if cfg.hotkey.open_window.is_empty() {
        cfg.hotkey.open_window = DEFAULT_HOTKEY.to_string();
        changed = true;
    }
    changed
}

/// 规范化目录字符串：去首尾空白与末尾分隔符（保留根路径如 `/`、`C:\`）。
pub fn normalize_dir_path(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    while s.len() > 1 && (s.ends_with('/') || s.ends_with('\\')) {
        // 保留 Windows 盘符根目录，例如 C:\
        let bytes = s.as_bytes();
        if bytes.len() == 3 && bytes[1] == b':' {
            break;
        }
        s.pop();
    }
    s
}

/// 从目录路径推导显示名称（取最后一段）。
pub fn dir_display_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(|c| c == '/' || c == '\\');
    trimmed
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .filter(|s| !s.is_empty() && !s.ends_with(':'))
        .map(|s| s.to_string())
        .unwrap_or_else(|| path.to_string())
}

/// 把目录登记到受管理列表（已存在则保留原分支），不改变当前激活目录。
pub fn register_install_dir(cfg: &mut Config, dir: &str) -> InstallEntry {
    let path = normalize_dir_path(dir);
    if let Some(entry) = cfg.install_dirs.iter().find(|e| e.path == path) {
        return entry.clone();
    }
    let entry = InstallEntry {
        path: path.clone(),
        name: dir_display_name(&path),
        branch: if cfg.branch.is_empty() { DEFAULT_BRANCH.to_string() } else { cfg.branch.clone() },
    };
    cfg.install_dirs.push(entry.clone());
    entry
}

/// 设置/切换当前安装目录：新目录按当前分支登记；已登记的目录恢复它自己的分支。
pub fn set_install_dir(cfg: &mut Config, dir: &str) {
    let path = normalize_dir_path(dir);
    if path.is_empty() {
        return;
    }
    cfg.install_dir = Some(path.clone());
    cfg.is_first_run = false;
    if let Some(entry) = cfg.install_dirs.iter().find(|e| e.path == path).cloned() {
        if !entry.branch.is_empty() {
            cfg.branch = entry.branch.clone();
            if cfg.branch != "local" {
                cfg.cloud_branch = cfg.branch.clone();
            }
        }
    } else {
        register_install_dir(cfg, &path);
    }
    save_config(cfg);
}

/// 从受管理列表移除目录（不会删除磁盘文件）。若移除的是当前目录，则自动切换到剩余的第一个目录。
/// 返回移除后的当前激活目录（没有则为 None）。
pub fn unregister_install_dir(cfg: &mut Config, dir: &str) -> Option<String> {
    let path = normalize_dir_path(dir);
    cfg.install_dirs.retain(|e| e.path != path);
    if cfg.install_dir.as_deref() == Some(path.as_str()) {
        if let Some(next) = cfg.install_dirs.first().cloned() {
            cfg.install_dir = Some(next.path.clone());
            if !next.branch.is_empty() {
                cfg.branch = next.branch.clone();
                if cfg.branch != "local" {
                    cfg.cloud_branch = cfg.branch.clone();
                }
            }
        } else {
            cfg.install_dir = None;
            cfg.is_first_run = false;
        }
    }
    save_config(cfg);
    cfg.install_dir.clone()
}

pub fn set_branch(cfg: &mut Config, branch: &str) {
    cfg.branch = branch.to_string();
    if !branch.is_empty() && branch != "local" {
        cfg.cloud_branch = branch.to_string();
    }
    // 同步更新当前激活目录记录的分支，切回该目录时可恢复
    if let Some(active) = cfg.install_dir.clone() {
        if let Some(entry) = cfg.install_dirs.iter_mut().find(|e| e.path == active) {
            entry.branch = branch.to_string();
        }
    }
    save_config(cfg);
}

pub fn get_branch(cfg: &Config) -> String {
    if cfg.branch.is_empty() {
        DEFAULT_BRANCH.to_string()
    } else {
        cfg.branch.clone()
    }
}

pub fn get_cloud_branch(cfg: &Config) -> String {
    if cfg.cloud_branch.is_empty() || cfg.cloud_branch == "local" {
        DEFAULT_BRANCH.to_string()
    } else {
        cfg.cloud_branch.clone()
    }
}

pub fn apply_proxy_patch(cfg: &mut Config, patch: &serde_json::Value) {
    if let Some(obj) = patch.as_object() {
        if let Some(v) = obj.get("autoConfigure").and_then(|v| v.as_bool()) {
            cfg.proxy.auto_configure = v;
        }
        if let Some(v) = obj.get("enabled").and_then(|v| v.as_bool()) {
            cfg.proxy.enabled = v;
        }
        if let Some(v) = obj.get("http").and_then(|v| v.as_str()) {
            cfg.proxy.http = v.to_string();
        }
        if let Some(v) = obj.get("https").and_then(|v| v.as_str()) {
            cfg.proxy.https = v.to_string();
        }
    }
    save_config(cfg);
}

pub fn apply_startup(cfg: &mut Config, value: &serde_json::Value) {
    let b = |k: &str| value.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    cfg.startup = StartupConfig {
        launch_on_boot: b("launchOnBoot"),
        minimize_to_tray: b("minimizeToTray"),
        auto_update: b("autoUpdate"),
        lightweight_mode: b("lightweightMode"),
    };
    save_config(cfg);
}

pub fn apply_hotkey(cfg: &mut Config, value: &serde_json::Value) {
    let enabled = value.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    let open = value
        .get("openWindow")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_HOTKEY)
        .to_string();
    cfg.hotkey = HotkeyConfig { enabled, open_window: open };
    save_config(cfg);
}

pub fn apply_accessibility(cfg: &mut Config, value: &serde_json::Value) {
    let old = cfg.accessibility.clone();
    let next = AccessibilityConfig {
        enabled: value.get("enabled").and_then(|v| v.as_bool()).unwrap_or(old.enabled),
        port: value
            .get("port")
            .and_then(|v| v.as_u64())
            .map(|p| p as u16)
            .filter(|p| *p > 0)
            .unwrap_or(old.port),
        allow_external: value
            .get("allowExternal")
            .and_then(|v| v.as_bool())
            .unwrap_or(old.allow_external),
        token: value
            .get("token")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or(old.token),
        interface_access: value
            .get("interfaceAccess")
            .and_then(|v| v.as_bool())
            .unwrap_or(old.interface_access),
    };
    cfg.accessibility = next;
    if cfg.accessibility.enabled && cfg.accessibility.token.as_deref().unwrap_or("").is_empty() {
        cfg.accessibility.token = Some(generate_token());
    }
    save_config(cfg);
}

pub fn regenerate_token(cfg: &mut Config) -> serde_json::Value {
    cfg.accessibility.token = Some(generate_token());
    save_config(cfg);
    cfg.accessibility.to_json()
}
