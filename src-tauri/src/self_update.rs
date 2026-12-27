use crate::config::{Config, PendingUpdate, SelfUpdateInfo};
use crate::logger;
use crate::network;
use crate::paths;
use crate::version::compare_version;
use regex::Regex;

const LOCAL_VERSION_CONTENT: &str = include_str!("../../src/js/version.js");
const SELF_UPDATE_BRANCH: &str = "master";
const SELF_UPDATE_VERSION_PATH: &str = "src/js/version.js";
const SELF_UPDATE_README_PATH: &str = "README.md";

pub fn parse_version_content(content: &str) -> Option<String> {
    if content.is_empty() {
        return None;
    }
    let full = Regex::new(
        r#"window\.OUA_VERSION\s*=\s*\{[\s\S]*?fullVersion\s*:\s*["']([^"']+)["']"#,
    )
    .ok()?;
    if let Some(c) = full.captures(content) {
        return Some(c[1].to_string());
    }
    let short = Regex::new(r#"window\.OUA_VERSION\s*=\s*\{[\s\S]*?version\s*:\s*["']([^"']+)["']"#).ok()?;
    short.captures(content).map(|c| c[1].to_string())
}

pub fn get_local_version() -> Option<String> {
    match parse_version_content(LOCAL_VERSION_CONTENT) {
        Some(v) => Some(v),
        None => {
            logger::warn("本地版本内容无法识别");
            None
        }
    }
}

pub fn get_remote_version(cfg: &Config) -> Result<String, String> {
    let url = format!("https://raw.githubusercontent.com/Rudan177/OUA/{SELF_UPDATE_BRANCH}/{SELF_UPDATE_VERSION_PATH}");
    let proxy = network::get_system_proxy(cfg);
    logger::info(&format!("获取远程版本: {url}"));
    let (status, body) = network::http_get_text(&url, 15, proxy.as_deref())?;
    if status == 200 {
        if let Some(v) = parse_version_content(&body) {
            logger::info(&format!("获取到远程版本: {v}"));
            return Ok(v);
        }
        return Err("远程版本文件格式无法识别".to_string());
    }
    Err(format!("HTTP {status}"))
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct DownloadLink {
    pub system: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub portable: bool,
    pub url: String,
}

pub fn parse_download_links(content: &str) -> Vec<DownloadLink> {
    let mut links = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches(['-', '*', '+']).trim();
        let mut parts = line.split_whitespace();
        let Some(system) = parts.next() else { continue };
        let Some(kind) = parts.next() else { continue };
        let Some(url) = parts.next() else { continue };
        let sys_l = system.to_lowercase();
        if sys_l != "windows" && sys_l != "linux" {
            continue;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            continue;
        }
        let kind_l = kind.to_lowercase();
        let known_type = matches!(kind, "免安装" | "安装") || matches!(kind_l.as_str(), "portable" | "setup");
        if !known_type {
            continue;
        }
        let portable = kind == "免安装" || kind_l.contains("portable");
        links.push(DownloadLink {
            system: system.to_string(),
            kind: kind.to_string(),
            portable,
            url: url.to_string(),
        });
    }
    links
}

pub fn get_download_links(cfg: &Config) -> Result<Vec<DownloadLink>, String> {
    let url = format!("https://raw.githubusercontent.com/Rudan177/OUA/{SELF_UPDATE_BRANCH}/{SELF_UPDATE_README_PATH}");
    let proxy = network::get_system_proxy(cfg);
    logger::info(&format!("获取下载链接: {url}"));
    let (status, body) = network::http_get_text(&url, 15, proxy.as_deref())?;
    if status == 200 {
        let links = parse_download_links(&body);
        logger::info(&format!("解析到 {} 条下载链接", links.len()));
        return Ok(links);
    }
    Err(format!("HTTP {status}"))
}

/// portable | installed
pub fn get_current_install_type() -> &'static str {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    #[cfg(target_os = "windows")]
    {
        let lower = exe.to_lowercase();
        if lower.contains("program files") {
            "installed"
        } else {
            "portable"
        }
    }
    #[cfg(target_os = "linux")]
    {
        if exe.ends_with(".AppImage") || exe.starts_with("/tmp/.mount_") {
            "portable"
        } else {
            "installed"
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        "portable"
    }
}

pub fn pick_download_for_os(links: &[DownloadLink]) -> Option<DownloadLink> {
    let os_key = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        return None;
    };
    let candidates: Vec<&DownloadLink> = links
        .iter()
        .filter(|l| l.system.to_lowercase() == os_key)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let current_type = get_current_install_type();
    let matching = candidates.iter().find(|l| {
        (current_type == "portable" && l.portable) || (current_type == "installed" && !l.portable)
    });
    Some((*matching.unwrap_or(&candidates[0])).clone())
}

pub fn check_update(cfg: &Config) -> serde_json::Value {
    let local = get_local_version();
    let mut remote: Option<String> = None;
    let mut links: Vec<DownloadLink> = Vec::new();
    match get_remote_version(cfg) {
        Ok(v) => remote = Some(v),
        Err(e) => logger::error(&format!("检查远程版本失败: {e}")),
    }
    match get_download_links(cfg) {
        Ok(l) => links = l,
        Err(e) => logger::warn(&format!("获取下载链接失败: {e}")),
    }

    let os_name = if cfg!(target_os = "windows") {
        "Windows".to_string()
    } else if cfg!(target_os = "linux") {
        "Linux".to_string()
    } else {
        paths::platform_name().to_string()
    };
    let download = pick_download_for_os(&links);

    let mut update_available = false;
    if let (Some(l), Some(r)) = (&local, &remote) {
        update_available = compare_version(r, l) > 0;
    }

    let mut pending_path: Option<String> = None;
    if update_available {
        if let (Some(pending), Some(r)) = (&cfg.self_update, &remote) {
            if &pending.version == r && std::path::Path::new(&pending.path).exists() {
                pending_path = Some(pending.path.clone());
                logger::info(&format!("检测到已下载的新版本文件: {}", pending.path));
            }
        }
    }

    serde_json::json!({
        "local": local,
        "remote": remote,
        "updateAvailable": update_available,
        "os": os_name,
        "installType": get_current_install_type(),
        "download": download,
        "pendingPath": pending_path
    })
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub struct DownloadResult {
    pub path: String,
    pub kind: String,
    pub portable: bool,
    pub system: String,
}

pub fn download_update<F: FnMut(u32, &str)>(cfg: &mut Config, mut progress: F) -> Result<DownloadResult, String> {
    let links = get_download_links(cfg)?;
    let download = pick_download_for_os(&links)
        .ok_or_else(|| "README.md 中未找到当前系统 (Windows/Linux) 的下载地址".to_string())?;

    let url_path = download
        .url
        .split(['?', '#'])
        .next()
        .unwrap_or(&download.url)
        .rsplit('/')
        .next()
        .unwrap_or("OUA-latest");
    let mut file_name = percent_decode(url_path);
    if file_name.is_empty() {
        file_name = "OUA-latest".to_string();
    }
    let target_dir = paths::downloads_dir();
    let _ = std::fs::create_dir_all(&target_dir);
    let target_path = target_dir.join(&file_name);
    let target_str = target_path.to_string_lossy().to_string();

    logger::info(&format!("开始下载更新: {} -> {target_str}", download.url));
    progress(0, "开始下载...");
    let proxy = network::get_system_proxy(cfg);
    network::download_file(&download.url, &target_str, 120, proxy.as_deref(), |p, _| {
        progress(p as u32, &format!("下载中 {p}%"));
    })?;
    logger::info(&format!("更新文件下载完成: {target_str}"));

    let mut remote: Option<String> = None;
    match get_remote_version(cfg) {
        Ok(v) => remote = Some(v),
        Err(e) => logger::warn(&format!("下载后获取远程版本失败: {e}")),
    }
    if let Some(v) = remote {
        cfg.self_update = Some(SelfUpdateInfo { version: v, path: target_str.clone() });
    }
    cfg.pending_update = Some(PendingUpdate { path: target_str.clone() });
    crate::config::save_config(cfg);

    Ok(DownloadResult {
        path: target_str,
        kind: download.kind,
        portable: download.portable,
        system: download.system,
    })
}
