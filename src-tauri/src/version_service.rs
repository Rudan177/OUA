use crate::config::Config;
use crate::logger;
use crate::network;
use crate::version::compare_version;
use regex::Regex;
use std::fs;
use std::path::Path;

pub fn parse_local_version_content(content: &str) -> Option<String> {
    let re = Regex::new(r#"const\s+VERSION\s*=\s*["']([^"']+)["']"#).ok()?;
    re.captures(content).map(|c| c[1].to_string())
}

pub fn get_local_version(install_dir: &str) -> Option<String> {
    if install_dir.trim().is_empty() {
        return None;
    }
    let dir = Path::new(install_dir);
    let candidates = [
        dir.join("main").join("Script").join("version.js"),
        dir.join("main").join("version.js"),
    ];
    for p in candidates {
        if p.exists() {
            match fs::read_to_string(&p) {
                Ok(content) => {
                    let v = parse_local_version_content(&content);
                    logger::info(&format!(
                        "读取本地版本: {} (来自: {})",
                        v.as_deref().unwrap_or("null"),
                        p.strip_prefix(dir).unwrap_or(&p).display()
                    ));
                    return v;
                }
                Err(e) => {
                    logger::error(&format!("读取本地版本失败: {e}"));
                    return None;
                }
            }
        }
    }
    logger::warn("版本文件不存在 (检查了 main/Script/version.js 和 main/version.js)");
    None
}

pub fn get_remote_version(cfg: &Config, branch: &str) -> Option<String> {
    logger::info(&format!("获取远程版本 (分支: {branch})"));
    let proxy = network::get_system_proxy(cfg);
    let base = format!("https://raw.githubusercontent.com/Rudan177/OOOInterface/{branch}/");
    let paths = ["main/Script/version.js", "main/version.js"];
    for vp in paths {
        let url = format!("{base}{vp}");
        logger::info(&format!("尝试获取版本文件: {url}"));
        match network::http_get_text(&url, 15, proxy.as_deref()) {
            Ok((200, body)) => {
                if let Some(v) = parse_local_version_content(&body) {
                    logger::info(&format!("获取到远程版本: {v} (来自: {vp})"));
                    return Some(v);
                }
                logger::info(&format!("版本文件 {vp} 内容无法识别"));
            }
            Ok((status, _)) => logger::info(&format!("版本文件 {vp} 获取失败: HTTP {status}")),
            Err(e) => logger::warn(&format!("版本文件 {vp} 请求异常: {e}")),
        }
    }
    logger::warn("远程版本文件不存在");
    None
}

pub fn compare_local_with_remote(local: &str, remote: &str) -> i32 {
    compare_version(local, remote)
}
