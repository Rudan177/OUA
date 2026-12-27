use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_FILE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
static CONSOLE_ENABLED: AtomicBool = AtomicBool::new(true);

pub fn init_logger(log_dir: &std::path::Path) {
    let _ = fs::create_dir_all(log_dir);
    let date = date_string();
    let path = log_dir.join(format!("oua-{date}.log"));
    let _ = LOG_FILE.set(Mutex::new(Some(path)));
}

pub fn set_console_enabled(enabled: bool) {
    CONSOLE_ENABLED.store(enabled, Ordering::Relaxed);
}

fn date_string() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = secs / 86400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn iso_timestamp() -> String {
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = dur.as_secs();
    let millis = dur.subsec_millis();
    let days = secs / 86400;
    let rem = secs % 86400;
    let (y, m, d) = civil_from_days(days as i64);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn log(level: &str, message: &str) {
    let entry = format!("[{}] [{}] {}", iso_timestamp(), level, message);
    if CONSOLE_ENABLED.load(Ordering::Relaxed) {
        println!("{entry}");
    }
    if let Some(lock) = LOG_FILE.get() {
        if let Ok(guard) = lock.lock() {
            if let Some(path) = guard.as_ref() {
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{entry}");
                }
            }
        }
    }
}

pub fn info(message: &str) {
    log("INFO", message);
}
pub fn warn(message: &str) {
    log("WARN", message);
}
pub fn error(message: &str) {
    log("ERROR", message);
}
