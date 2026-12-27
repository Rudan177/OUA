use crate::logger;
use std::fs;
use std::path::Path;

pub fn get_directory_contents(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            out.push(e.file_name().to_string_lossy().to_string());
        }
    }
    out
}

pub fn has_write_permission(dir: &Path) -> bool {
    let check = if dir.exists() {
        dir.to_path_buf()
    } else {
        dir.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| dir.to_path_buf())
    };
    let check = if check.as_os_str().is_empty() { Path::new(".").to_path_buf() } else { check };
    match fs::metadata(&check) {
        Ok(meta) => {
            if meta.permissions().readonly() {
                return false;
            }
            // 实际尝试创建并删除一个探测文件，避免只读挂载/权限位误判
            let probe = check.join(format!(".ouax-write-test-{}", std::process::id()));
            match fs::write(&probe, b"test") {
                Ok(_) => {
                    let _ = fs::remove_file(&probe);
                    true
                }
                Err(e) => {
                    logger::error(&format!("没有写入权限: {} 错误: {e}", dir.display()));
                    false
                }
            }
        }
        Err(e) => {
            logger::error(&format!("没有写入权限: {} 错误: {e}", dir.display()));
            false
        }
    }
}

/// 检测目录结构类型: empty | valid | incomplete | not-ooointerface
pub fn check_folder_structure(dir: &Path) -> &'static str {
    if !dir.exists() {
        logger::info(&format!("目录不存在，视为空目录: {}", dir.display()));
        return "empty";
    }
    let contents = get_directory_contents(dir);
    if contents.is_empty() {
        return "empty";
    }
    let required = crate::zip::REQUIRED_ITEMS;
    let missing = required.iter().filter(|r| !contents.iter().any(|c| c == *r)).count();
    if missing == required.len() {
        return "not-ooointerface";
    }
    if missing > 0 {
        return "incomplete";
    }
    "valid"
}
