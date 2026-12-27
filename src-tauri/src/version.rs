/// 版本号比较：与 Electron 版 utils/compareVersion.js 完全一致。
/// - X.Y 主版本前两段判定 LTS 等级（第三段不参与）
/// - :NN 构建号判定正式版等级
/// - 后缀首字母 R=正式版、B=尝鲜版（B 高于 R）
#[derive(Debug, Clone, Default)]
pub struct ParsedVersion {
    pub main_parts: Vec<i64>,
    pub build: Option<i64>,
    pub suffix: Option<String>,
    pub branch_type: i32,
}

pub fn parse_version(version: &str) -> ParsedVersion {
    let cleaned = version.trim().trim_start_matches(['v', 'V']);
    let mut main_part = cleaned.to_string();
    let mut metadata = String::new();

    if let Some(idx) = cleaned.find(':') {
        main_part = cleaned[..idx].to_string();
        metadata = cleaned[idx + 1..].to_string();
    }

    let mut suffix = String::new();
    if let Some(idx) = main_part.find('-') {
        suffix = main_part[idx + 1..].to_string();
        main_part = main_part[..idx].to_string();
    }

    let main_parts: Vec<i64> = main_part
        .split('.')
        .map(|p| p.trim().parse::<i64>().unwrap_or(0))
        .collect();

    let mut build = None;
    if !metadata.is_empty() {
        let digits: String = metadata.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            build = digits.parse::<i64>().ok();
        }
        if let Some(idx) = metadata.find('-') {
            suffix = metadata[idx + 1..].to_string();
        }
    }

    let mut branch_type = 0;
    if let Some(first) = suffix.chars().next() {
        match first.to_ascii_uppercase() {
            'R' => branch_type = 1,
            'B' => branch_type = 2,
            _ => {}
        }
    }

    ParsedVersion {
        main_parts,
        build,
        suffix: if suffix.is_empty() { None } else { Some(suffix) },
        branch_type,
    }
}

fn split_suffix(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut current_digit: Option<bool> = None;
    for ch in s.chars() {
        let is_digit = ch.is_ascii_digit();
        if let Some(prev) = current_digit {
            if prev != is_digit {
                parts.push(std::mem::take(&mut current));
            }
        }
        current_digit = Some(is_digit);
        current.push(ch);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn compare_suffix_natural(a: &str, b: &str) -> i32 {
    let a = split_suffix(a);
    let b = split_suffix(b);
    let len = a.len().max(b.len());
    for i in 0..len {
        match (a.get(i), b.get(i)) {
            (None, _) => return -1,
            (_, None) => return 1,
            (Some(x), Some(y)) => {
                if x == y {
                    continue;
                }
                let nx = x.chars().all(|c| c.is_ascii_digit()) && !x.is_empty();
                let ny = y.chars().all(|c| c.is_ascii_digit()) && !y.is_empty();
                if nx && ny {
                    let xi = x.parse::<i64>().unwrap_or(0);
                    let yi = y.parse::<i64>().unwrap_or(0);
                    if xi != yi {
                        return if xi > yi { 1 } else { -1 };
                    }
                } else if x != y {
                    return if x < y { -1 } else { 1 };
                }
            }
        }
    }
    0
}

pub fn compare_version(v1: &str, v2: &str) -> i32 {
    let p1 = parse_version(v1);
    let p2 = parse_version(v2);

    for i in 0..2 {
        let a = *p1.main_parts.get(i).unwrap_or(&0);
        let b = *p2.main_parts.get(i).unwrap_or(&0);
        if a > b {
            return 1;
        }
        if a < b {
            return -1;
        }
    }

    match (p1.build, p2.build) {
        (Some(a), Some(b)) => {
            if a > b {
                return 1;
            }
            if a < b {
                return -1;
            }
        }
        (Some(_), None) => return 1,
        (None, Some(_)) => return -1,
        (None, None) => {}
    }

    if p1.branch_type > p2.branch_type {
        return 1;
    }
    if p1.branch_type < p2.branch_type {
        return -1;
    }

    match (&p1.suffix, &p2.suffix) {
        (Some(a), Some(b)) => {
            let d = compare_suffix_natural(a, b);
            if d != 0 {
                return d;
            }
        }
        (Some(_), None) => return 1,
        (None, Some(_)) => return -1,
        (None, None) => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_versions() {
        assert_eq!(compare_version("0.9.6:150-BS150", "0.9.6:150-BS149"), 1);
        assert_eq!(compare_version("0.9.6", "0.10.0"), -1);
        assert_eq!(compare_version("0.9.6", "0.9.7"), 0);
        assert_eq!(compare_version("5.2", "5.2.1"), 0);
        assert_eq!(compare_version("0.4.1:01-BS61", "0.4.1:01-BS12"), 1);
        assert_eq!(compare_version("0.4.1:01-BS61", "0.4.1:01-RS61"), 1);
    }
}
