use crate::config::Config;
use crate::logger;
use crate::paths;
use std::fs;
use std::path::Path;
use std::process::Command;

fn clear_directory_preserving(dir: &Path, label: &str) {
    if dir.exists() {
        if let Err(e) = fs::remove_dir_all(dir) {
            logger::warn(&format!("清除{label}失败: {e}"));
            return;
        }
    }
    let _ = fs::create_dir_all(dir);
    logger::info(&format!("{label}已清除"));
}

fn delete_config_file() {
    let path = paths::config_file();
    if path.exists() {
        match fs::remove_file(&path) {
            Ok(_) => logger::info("配置文件已删除"),
            Err(e) => logger::warn(&format!("删除配置文件失败: {e}")),
        }
    }
}

/// 清理用户数据：临时目录、日志、缓存、配置文件
pub fn clean_user_data() {
    clear_directory_preserving(&paths::temp_dir(), "临时目录");
    clear_directory_preserving(&paths::log_dir(), "日志目录");
    clear_directory_preserving(&paths::cache_dir(), "缓存目录");
    delete_config_file();
}

/// 删除已配置的 OOOInterface 安装目录
pub fn remove_install_dir(cfg: &Config) {
    let Some(dir) = cfg.install_dir.as_deref() else {
        logger::info("卸载跳过：安装目录不存在或未设置");
        return;
    };
    let path = Path::new(dir);
    if dir.trim().is_empty() || !path.exists() {
        logger::info("卸载跳过：安装目录不存在或未设置");
        return;
    }
    match fs::remove_dir_all(path) {
        Ok(_) => logger::info(&format!("安装目录已删除: {dir}")),
        Err(e) => logger::warn(&format!("删除安装目录失败: {e}")),
    }
}

/// 用系统默认程序打开文件或 URL。
pub fn open_path(target: &str) -> Result<(), String> {
    if target.trim().is_empty() {
        return Err("无效的路径".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", target]);
        cmd.creation_flags(0x08000000);
        cmd.spawn().map(|_| ()).map_err(|e| format!("打开失败: {e}"))
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("打开失败: {e}"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Command::new("open").arg(target).spawn().map(|_| ()).map_err(|e| format!("打开失败: {e}"))
    }
}

/// 诊断临时目录可写性（对应 diagnose-git IPC）
pub fn diagnose_temp_dir() -> serde_json::Value {
    let dir = paths::temp_dir();
    let mut exists = false;
    let mut writable = false;
    let mut error: Option<String> = None;
    if fs::create_dir_all(&dir).is_ok() {
        exists = dir.exists();
        let probe = dir.join(format!("test-write-{}.txt", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)));
        match fs::write(&probe, b"test").and_then(|_| fs::remove_file(&probe)) {
            Ok(_) => writable = true,
            Err(e) => error = Some(e.to_string()),
        }
    }
    let mut v = serde_json::json!({
        "tempDir": dir.to_string_lossy(),
        "tempDirExists": exists,
        "tempDirWritable": writable
    });
    if let Some(e) = error {
        v["tempDirError"] = serde_json::Value::String(e);
    }
    v
}

/// 开机自启：Windows 写入 HKCU Run；Linux 写入 ~/.config/autostart/oua.desktop。
pub fn apply_autostart(launch_on_boot: bool) {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    if exe.is_empty() {
        return;
    }
    if cfg!(target_os = "windows") {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
            if launch_on_boot {
                let value = format!("\"{exe}\" --silent");
                let _ = Command::new("reg")
                    .args(["add", run_key, "/v", "OUA", "/t", "REG_SZ", "/d", &value, "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            } else {
                let _ = Command::new("reg")
                    .args(["delete", run_key, "/v", "OUA", "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            }
        }
    } else {
        let home = paths::home_dir();
        let autostart_dir = home.join(".config").join("autostart");
        let desktop = autostart_dir.join("oua.desktop");
        if launch_on_boot {
            let _ = fs::create_dir_all(&autostart_dir);
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=OUA\nComment=OOOInterface Update Assistant\nExec=\"{exe}\" --silent\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
            );
            let _ = fs::write(desktop, content);
        } else if desktop.exists() {
            let _ = fs::remove_file(desktop);
        }
    }
}

