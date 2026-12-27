use crate::logger;
use crate::paths;
use flate2::read::DeflateDecoder;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const REQUIRED_ITEMS: [&str; 3] = ["images", "main", "manifest.json"];
pub const ACCEPTABLE_ITEMS: [&str; 5] = ["images", "main", "manifest.json", "README.md", ".gitignore"];

fn le_u16(b: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(off)?, *b.get(off + 1)?]))
}
fn le_u32(b: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(off)?,
        *b.get(off + 1)?,
        *b.get(off + 2)?,
        *b.get(off + 3)?,
    ]))
}

fn sanitize_entry_path(name: &str) -> Option<PathBuf> {
    let normalized = name.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        let p = Path::new(part);
        if p.components().any(|c| !matches!(c, Component::Normal(_))) {
            return None;
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// 解压 ZIP 到 dest_dir（支持 stored 与 deflate，校验路径穿越）。
pub fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let data = fs::read(zip_path).map_err(|e| format!("读取压缩包失败: {e}"))?;
    if data.len() < 22 {
        return Err("压缩包格式无效".to_string());
    }
    // 查找 EOCD（从末尾向前搜索 0x06054b50）
    let min_pos = data.len().saturating_sub(65557);
    let mut eocd = None;
    let mut i = data.len().saturating_sub(22);
    loop {
        if data.get(i..i + 4) == Some(b"PK\x05\x06") {
            eocd = Some(i);
            break;
        }
        if i == min_pos {
            break;
        }
        i -= 1;
    }
    let eocd = eocd.ok_or_else(|| "压缩包格式无效（未找到目录结束记录）".to_string())?;
    let total_entries = le_u16(&data, eocd + 10).unwrap_or(0) as usize;
    let cd_offset = le_u32(&data, eocd + 16).unwrap_or(0) as usize;
    let mut pos = cd_offset;
    fs::create_dir_all(dest_dir).map_err(|e| format!("创建临时目录失败: {e}"))?;

    for _ in 0..total_entries {
        if data.get(pos..pos + 4) != Some(b"PK\x01\x02") {
            break;
        }
        let flags = le_u16(&data, pos + 8).unwrap_or(0);
        let method = le_u16(&data, pos + 10).unwrap_or(0);
        let comp_size = le_u32(&data, pos + 20).unwrap_or(0) as usize;
        let name_len = le_u16(&data, pos + 28).unwrap_or(0) as usize;
        let extra_len = le_u16(&data, pos + 30).unwrap_or(0) as usize;
        let comment_len = le_u16(&data, pos + 32).unwrap_or(0) as usize;
        let local_offset = le_u32(&data, pos + 42).unwrap_or(0) as usize;
        let name_bytes = data
            .get(pos + 46..pos + 46 + name_len)
            .ok_or_else(|| "压缩包目录损坏".to_string())?;
        let name = String::from_utf8_lossy(name_bytes).to_string();
        pos += 46 + name_len + extra_len + comment_len;

        if flags & 0x1 != 0 {
            return Err("不支持加密的压缩包".to_string());
        }
        if name.ends_with('/') || name.ends_with('\\') {
            continue;
        }
        let Some(rel) = sanitize_entry_path(&name) else {
            logger::warn(&format!("跳过不安全的压缩包路径: {name}"));
            continue;
        };
        if data.get(local_offset..local_offset + 4) != Some(b"PK\x03\x04") {
            return Err(format!("压缩包条目损坏: {name}"));
        }
        let local_name_len = le_u16(&data, local_offset + 26).unwrap_or(0) as usize;
        let local_extra_len = le_u16(&data, local_offset + 28).unwrap_or(0) as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let compressed = data
            .get(data_start..data_start + comp_size)
            .ok_or_else(|| format!("压缩包数据损坏: {name}"))?;

        let mut out = Vec::new();
        match method {
            0 => out.extend_from_slice(compressed),
            8 => {
                let mut decoder = DeflateDecoder::new(compressed);
                decoder
                    .read_to_end(&mut out)
                    .map_err(|e| format!("解压失败 {name}: {e}"))?;
            }
            other => return Err(format!("不支持的压缩方式 {other}: {name}")),
        }
        let out_path = dest_dir.join(&rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        let mut f = fs::File::create(&out_path).map_err(|e| format!("写入文件失败 {name}: {e}"))?;
        f.write_all(&out).map_err(|e| format!("写入文件失败 {name}: {e}"))?;
    }
    Ok(())
}

pub fn copy_directory(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("创建目录失败: {e}"))?;
    let entries = fs::read_dir(src).map_err(|e| format!("读取目录失败: {e}"))?;
    for entry in entries.flatten() {
        let src_path = entry.path();
        let dest_path = dest.join(entry.file_name());
        if src_path.is_dir() {
            copy_directory(&src_path, &dest_path)?;
        } else {
            fs::copy(&src_path, &dest_path).map_err(|e| format!("复制文件失败: {e}"))?;
        }
    }
    Ok(())
}

fn list_names(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            out.push(e.file_name().to_string_lossy().to_string());
        }
    }
    out
}

fn has_all_required(names: &[String]) -> bool {
    REQUIRED_ITEMS.iter().all(|r| names.iter().any(|n| n == r))
}

fn find_source_dir(extract_dir: &Path) -> Result<PathBuf, String> {
    let contents = list_names(extract_dir);
    if has_all_required(&contents) {
        return Ok(extract_dir.to_path_buf());
    }
    let dirs: Vec<String> = contents
        .into_iter()
        .filter(|name| extract_dir.join(name).is_dir())
        .collect();
    if dirs.len() == 1 {
        let sub = extract_dir.join(&dirs[0]);
        let sub_contents = list_names(&sub);
        if has_all_required(&sub_contents) {
            return Ok(sub);
        }
    }
    Err(format!(
        "压缩包结构不符合要求。\n请确保压缩包内直接包含：\n  - {}\n（如果压缩包内有一个文件夹包含这些文件，也会被自动识别）",
        REQUIRED_ITEMS.join("\n  - ")
    ))
}

/// 清空目录内容，但保留 keep 中列出的直接子项（例如 main/Themes）。
fn clear_directory_except(dir: &Path, keep: &[&str]) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("读取目录失败: {e}"))?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if keep.iter().any(|k| *k == name) {
            continue;
        }
        let p = entry.path();
        if p.is_dir() {
            fs::remove_dir_all(&p).map_err(|e| format!("删除旧目录失败: {e}"))?;
        } else {
            let _ = fs::remove_file(&p);
        }
    }
    Ok(())
}

/// 复制 main 目录内容到已清空（或新建）的目标 main；skip_themes 时跳过源中的 Themes 子目录，
/// 从而保留目标已有的 main/Themes 不被覆盖、不被删除。
fn copy_main_contents(src_main: &Path, dest_main: &Path, skip_themes: bool) -> Result<(), String> {
    let entries = fs::read_dir(src_main).map_err(|e| format!("读取目录失败: {e}"))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if skip_themes && name == "Themes" {
            logger::info("保留本地 main/Themes，跳过覆盖");
            continue;
        }
        let src_path = entry.path();
        let dest_path = dest_main.join(&name);
        if src_path.is_dir() {
            copy_directory(&src_path, &dest_path)?;
        } else {
            fs::copy(&src_path, &dest_path).map_err(|e| format!("复制文件失败: {e}"))?;
        }
    }
    Ok(())
}

/// 解压并校验 ZIP，然后按白名单覆盖复制到安装目录（与 Electron 版 zipService 一致）。
/// 更新保护规则：
/// - 安装目录根部的 themes/、file/ 永远不会被覆盖或删除；
/// - main/Themes 若已存在则完整保留（不覆盖、不删除、不清理）；
/// - main/Themes 不存在时（首次安装）才从压缩包复制。
pub fn extract_and_validate_zip<F: FnMut(u32, &str)>(
    zip_path: &Path,
    target_dir: &Path,
    mut progress: F,
) -> Result<bool, String> {
    if !zip_path.exists() {
        return Err("压缩包文件不存在".to_string());
    }
    let temp_root = paths::temp_dir();
    let _ = fs::create_dir_all(&temp_root);
    let temp_dir = temp_root.join(format!("zip-import-{}", uuid::Uuid::new_v4().simple()));
    let result = (|| -> Result<bool, String> {
        progress(10, "正在解压文件...");
        logger::info(&format!("开始解压: {} -> {}", zip_path.display(), temp_dir.display()));
        extract_zip(zip_path, &temp_dir)?;
        logger::info("解压完成");

        progress(35, "正在校验文件结构...");
        let source_dir = find_source_dir(&temp_dir)?;
        logger::info(&format!("源目录: {}", source_dir.display()));

        let source_contents = list_names(&source_dir);
        let unknown: Vec<&String> = source_contents
            .iter()
            .filter(|i| !ACCEPTABLE_ITEMS.contains(&i.as_str()))
            .collect();
        if !unknown.is_empty() {
            logger::warn(&format!(
                "发现未预期的文件/目录: {}，将继续导入",
                unknown.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            ));
        }

        progress(50, "准备安装目录...");
        fs::create_dir_all(target_dir).map_err(|e| format!("创建安装目录失败: {e}"))?;

        progress(65, "正在复制文件...");
        logger::info(&format!("开始复制文件到: {}", target_dir.display()));
        for item in &source_contents {
            // 根目录 user 数据：file/ 与 themes/ 永远不参与覆盖
            if item == "file" || item == "themes" {
                logger::info(&format!("保留根目录 {item}/，不覆盖"));
                continue;
            }
            if !ACCEPTABLE_ITEMS.contains(&item.as_str()) {
                logger::info(&format!("跳过文件: {item}"));
                continue;
            }
            let src_path = source_dir.join(item);
            let dest_path = target_dir.join(item);
            if item == "main" && src_path.is_dir() {
                let local_themes = dest_path.join("Themes");
                let keep_themes = local_themes.exists();
                if dest_path.exists() {
                    fs::create_dir_all(&dest_path).map_err(|e| format!("创建目录失败: {e}"))?;
                    clear_directory_except(&dest_path, if keep_themes { &["Themes"] } else { &[] })?;
                } else {
                    fs::create_dir_all(&dest_path).map_err(|e| format!("创建目录失败: {e}"))?;
                }
                copy_main_contents(&src_path, &dest_path, keep_themes)?;
                logger::info(&format!(
                    "已复制目录: main（main/Themes {}）",
                    if keep_themes { "保持本地不覆盖" } else { "首次安装从压缩包复制" }
                ));
                continue;
            }
            if dest_path.exists() {
                if dest_path.is_dir() {
                    fs::remove_dir_all(&dest_path).map_err(|e| format!("删除旧目录失败: {e}"))?;
                } else {
                    let _ = fs::remove_file(&dest_path);
                }
            }
            if src_path.is_dir() {
                copy_directory(&src_path, &dest_path)?;
                logger::info(&format!("已复制目录: {item}"));
            } else {
                fs::copy(&src_path, &dest_path).map_err(|e| format!("复制文件失败: {e}"))?;
                logger::info(&format!("已复制文件: {item}"));
            }
        }

        progress(90, "正在清理临时文件...");
        let _ = fs::remove_dir_all(&temp_dir);
        progress(100, "导入完成");
        logger::info("本地导入完成");
        Ok(true)
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&temp_dir);
    }
    result
}
