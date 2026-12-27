use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// 用户数据根目录：与 Electron 版保持一致（Windows: %APPDATA%\oua，Linux: ~/.config/oua）。
pub fn storage_dir() -> PathBuf {
    if let Ok(v) = env::var("OUAX_USER_DATA") {
        if !v.trim().is_empty() {
            return PathBuf::from(v);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("oua");
            }
        }
        if let Ok(profile) = env::var("USERPROFILE") {
            return PathBuf::from(profile).join("AppData").join("Roaming").join("oua");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("oua");
            }
        }
        if let Ok(home) = env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home).join(".config").join("oua");
            }
        }
    }
    env::temp_dir().join("oua")
}

pub fn temp_dir() -> PathBuf {
    storage_dir().join("temp")
}
pub fn log_dir() -> PathBuf {
    storage_dir().join("logs")
}
pub fn cache_dir() -> PathBuf {
    storage_dir().join("cache")
}
pub fn config_file() -> PathBuf {
    storage_dir().join("config.json")
}

/// 下载目录：Linux 遵循 XDG user-dirs 配置，Windows 使用 %USERPROFILE%\Downloads。
pub fn downloads_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = env::var("USERPROFILE") {
            if !profile.trim().is_empty() {
                return PathBuf::from(profile).join("Downloads");
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = env::var("HOME") {
            if let Ok(content) = fs::read_to_string(Path::new(&home).join(".config/user-dirs.dirs")) {
                for line in content.lines() {
                    if let Some(rest) = line.trim().strip_prefix("XDG_DOWNLOAD_DIR=") {
                        let p = rest.trim().trim_matches('"').replace("$HOME", &home);
                        if !p.is_empty() {
                            return PathBuf::from(p);
                        }
                    }
                }
            }
            return Path::new(&home).join("Downloads");
        }
    }
    env::temp_dir().join("downloads")
}

pub fn user_paths() -> serde_json::Value {
    let home = home_dir();
    let desktop = home.join("Desktop");
    let documents = home.join("Documents");
    #[cfg(target_os = "windows")]
    let app_data = env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| home.clone());
    #[cfg(not(target_os = "windows"))]
    let app_data = env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".config"));
    serde_json::json!({
        "documents": documents.to_string_lossy(),
        "desktop": desktop.to_string_lossy(),
        "home": home.to_string_lossy(),
        "appData": app_data.to_string_lossy()
    })
}

pub fn home_dir() -> PathBuf {
    env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| env::temp_dir())
}

pub fn platform_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "win32"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(target_os = "macos")]
    {
        "darwin"
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        "unknown"
    }
}

pub fn is_windows() -> bool {
    cfg!(target_os = "windows")
}
