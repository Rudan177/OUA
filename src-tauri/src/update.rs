use crate::config::Config;
use crate::logger;
use crate::network;
use crate::paths;
use crate::zip;
use std::fs;
use std::path::Path;

pub fn get_zip_url(branch: &str) -> String {
    let base = "https://github.com/Rudan177/OOOInterface/archive/refs/heads";
    match branch {
        "LTS" => format!("{base}/LTS.zip"),
        "main" => format!("{base}/main.zip"),
        "test" => format!("{base}/test.zip"),
        _ => format!("{base}/LTS.zip"),
    }
}

pub fn clear_directory(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return fs::create_dir_all(dir).map_err(|e| e.to_string());
    }
    let rd = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn download_zip<F: FnMut(u32, &str)>(
    cfg: &Config,
    url: &str,
    target_path: &Path,
    progress: &mut F,
) -> Result<(), String> {
    let proxy = network::get_system_proxy(cfg);
    logger::info(&format!("开始下载 ZIP: {url} -> {}", target_path.display()));
    let target_str = target_path.to_string_lossy().to_string();
    network::download_file(url, &target_str, 120, proxy.as_deref(), |percent, _| {
        progress(percent as u32, &format!("下载中 {percent}%"));
    })
}

pub fn download_and_extract<F: FnMut(u32, &str)>(
    cfg: &Config,
    target_dir: &str,
    branch: &str,
    progress: &mut F,
    clear_target: bool,
) -> Result<(), String> {
    let temp_dir = paths::temp_dir();
    let _ = fs::create_dir_all(&temp_dir);
    let zip_path = temp_dir.join(format!("oua-download-{branch}-{}.zip", uuid::Uuid::new_v4().simple()));
    let target = Path::new(target_dir);

    let result = (|| -> Result<(), String> {
        progress(0, "开始下载...");
        let url = get_zip_url(branch);
        download_zip(cfg, &url, &zip_path, progress)?;

        if clear_target {
            progress(70, "正在清空目标目录...");
            clear_directory(target)?;
        }

        progress(80, "正在解压...");
        zip::extract_and_validate_zip(&zip_path, target, |p, msg| {
            let mapped = 80 + ((p as f64) * 0.2).round() as u32;
            progress(mapped, if msg.is_empty() { "正在解压..." } else { msg });
        })?;

        logger::info(&format!("ZIP 下载并解压完成: {target_dir}"));
        progress(100, "完成");
        Ok(())
    })();

    if zip_path.exists() {
        let _ = fs::remove_file(&zip_path);
    }
    result
}

pub fn first_install<F: FnMut(u32, &str)>(
    cfg: &Config,
    target_dir: &str,
    progress: &mut F,
) -> Result<bool, String> {
    logger::info(&format!("首次安装到: {target_dir}"));
    let res = download_and_extract(cfg, target_dir, "LTS", progress, false);
    match res {
        Ok(_) => {
            logger::info("首次安装完成");
            Ok(true)
        }
        Err(e) => {
            logger::error(&format!("首次安装失败: {e}"));
            Err(network::format_error(&e))
        }
    }
}

pub fn force_overwrite<F: FnMut(u32, &str)>(
    cfg: &Config,
    target_dir: &str,
    branch: &str,
    progress: &mut F,
) -> Result<bool, String> {
    logger::info(&format!("强制覆盖更新: {target_dir} (分支: {branch})"));
    let res = download_and_extract(cfg, target_dir, branch, progress, true);
    match res {
        Ok(_) => {
            logger::info("强制覆盖更新完成");
            Ok(true)
        }
        Err(e) => {
            logger::error(&format!("强制覆盖更新失败: {e}"));
            Err(network::format_error(&e))
        }
    }
}

pub fn update_app<F: FnMut(u32, &str)>(
    cfg: &Config,
    target_dir: &str,
    branch: &str,
    progress: &mut F,
) -> Result<bool, String> {
    logger::info(&format!("更新应用: {target_dir} (分支: {branch})"));
    let res = download_and_extract(cfg, target_dir, branch, progress, false);
    match res {
        Ok(_) => {
            logger::info("应用更新完成");
            Ok(true)
        }
        Err(e) => {
            logger::error(&format!("应用更新失败: {e}"));
            Err(network::format_error(&e))
        }
    }
}

pub fn switch_branch<F: FnMut(u32, &str)>(
    cfg: &Config,
    target_dir: &str,
    branch: &str,
    progress: &mut F,
) -> Result<bool, String> {
    logger::info(&format!("切换到分支: {branch}"));
    update_app(cfg, target_dir, branch, progress)
}
