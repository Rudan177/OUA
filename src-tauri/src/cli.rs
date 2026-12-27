use crate::app_service;
use crate::config::{self, Config};
use crate::folder;
use crate::logger;
use crate::paths;
use crate::update;
use crate::version_service;
use crate::zip;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

const PROGRESS_BAR_WIDTH: usize = 30;

fn out(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

struct Progress {
    last: Option<Instant>,
}

impl Progress {
    fn new() -> Self {
        Self { last: None }
    }
    fn render(&mut self, percent: u32, message: &str) {
        let now = Instant::now();
        if let Some(last) = self.last {
            if now.duration_since(last) < Duration::from_millis(50) {
                return;
            }
        }
        self.last = Some(now);
        let p = percent.min(100);
        let filled = ((p as usize * PROGRESS_BAR_WIDTH) as f64 / 100.0).round() as usize;
        let bar = format!("{}{}", "█".repeat(filled), "░".repeat(PROGRESS_BAR_WIDTH - filled));
        let suffix = if message.is_empty() { String::new() } else { format!(" {message}") };
        let line = format!("[{bar}] {p:>3}%{suffix}");
        let line: String = line.chars().take(100).collect();
        let _ = write!(std::io::stdout(), "\r{line}");
        let _ = std::io::stdout().flush();
    }
    fn finish(&mut self) {
        let _ = writeln!(std::io::stdout());
        self.last = None;
    }
}

fn resolve_path(p: &str) -> PathBuf {
    let path = Path::new(p);
    if path.is_absolute() {
        normalize_lexically(path)
    } else {
        let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        normalize_lexically(&base.join(path))
    }
}

fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim().to_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_port(v: &str) -> Option<u16> {
    let v = v.trim();
    if v.is_empty() || !v.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let p: u32 = v.parse().ok()?;
    if (1..=65535).contains(&p) {
        Some(p as u16)
    } else {
        None
    }
}

fn local_ipv4(port: u16) -> String {
    let ip = (|| -> Option<String> {
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("8.8.8.8:80").ok()?;
        let addr = socket.local_addr().ok()?;
        let v4 = addr.ip().to_string();
        if v4.contains('.') {
            Some(v4)
        } else {
            None
        }
    })();
    match ip {
        Some(ip) => format!("{ip}:{port}"),
        None => format!("127.0.0.1:{port}"),
    }
}

fn is_local_branch(branch: &str) -> bool {
    branch == "local"
}

fn branch_label(branch: &str) -> &str {
    match branch {
        "LTS" => "LTS",
        "main" => "Release",
        "test" => "Beta",
        "local" => "Local",
        other => other,
    }
}

fn resolve_branch_name(name: &str) -> Option<&'static str> {
    match name.trim().to_lowercase().as_str() {
        "lts" | "长期支持版" => Some("LTS"),
        "release" | "main" | "正式版" => Some("main"),
        "beta" | "test" | "尝鲜版" => Some("test"),
        _ => None,
    }
}

fn normalize_hotkey(raw: &str) -> Option<String> {
    let parts: Vec<&str> = raw.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 {
        return None;
    }
    let mut mods: Vec<&str> = Vec::new();
    let mut main_key: Option<String> = None;
    for part in parts {
        let p = part.to_lowercase();
        match p.as_str() {
            "ctrl" | "control" | "^" => {
                if !mods.contains(&"Ctrl") {
                    mods.push("Ctrl");
                }
            }
            "alt" | "cmd" | "command" => {
                if !mods.contains(&"Alt") {
                    mods.push("Alt");
                }
            }
            "shift" => {
                if !mods.contains(&"Shift") {
                    mods.push("Shift");
                }
            }
            "super" | "meta" | "win" => {
                if !mods.contains(&"Super") {
                    mods.push("Super");
                }
            }
            _ => {
                main_key = Some(if part.chars().count() == 1 {
                    part.to_uppercase()
                } else {
                    part.to_string()
                });
            }
        }
    }
    let main_key = main_key?;
    if mods.is_empty() {
        return None;
    }
    mods.push("__MAIN__");
    Some(mods.join("+").replace("__MAIN__", &main_key))
}

fn version_info(cfg: &Config) -> (String, String, String, String) {
    let branch = config::get_branch(cfg);
    let local = cfg
        .install_dir
        .as_deref()
        .filter(|d| !d.is_empty())
        .and_then(version_service::get_local_version)
        .unwrap_or_else(|| "Unknown".to_string());
    let remote = version_service::get_remote_version(cfg, &branch).unwrap_or_else(|| "Unknown".to_string());
    (branch.clone(), branch_label(&branch).to_string(), local, remote)
}

fn cmd_update(cfg: &Config) -> i32 {
    if is_local_branch(&config::get_branch(cfg)) {
        out("Currently in Local Mode. Enter **oua change mode Cloud** to switch. ");
        return 0;
    }
    let (_branch, label, local, remote) = version_info(cfg);
    out(&format!("UPDATE BRANCH: {label}"));
    out(&format!("LATEST VERSION: {remote}"));
    out(&format!("LOCAL VERSION: {local}"));
    if remote != "Unknown" && local != "Unknown" && version_service::compare_local_with_remote(&local, &remote) < 0 {
        out("New version availabel. Enter **oua upgrade** to install. ");
    }
    0
}

fn cmd_upgrade(cfg: &mut Config) -> i32 {
    if is_local_branch(&config::get_branch(cfg)) {
        out("Currently in Local Mode. Enter **oua change mode Local** to switch.");
        return 0;
    }
    let (branch, label, local, remote) = version_info(cfg);
    if remote == "Unknown" || local == "Unknown" {
        out("Failed to load version list. Please try again. ");
        return 1;
    }
    let Some(install_dir) = cfg.install_dir.clone().filter(|d| !d.is_empty()) else {
        out("Failed to load version list. Please try again. ");
        return 1;
    };
    if version_service::compare_local_with_remote(&local, &remote) >= 0 {
        out("Failed to load version list. Please try again. ");
        return 1;
    }
    logger::info(&format!("CLI 升级: {install_dir} (分支: {branch})"));
    out(&format!("Updating from {local} to {remote}..."));
    let mut prog = Progress::new();
    let snapshot = cfg.clone();
    let result = update::update_app(&snapshot, &install_dir, &branch, &mut |p, msg| {
        prog.render(p, msg);
    });
    prog.finish();
    if let Err(e) = result {
        out(&format!("Failed: {e}"));
        return 1;
    }
    let new_local = version_service::get_local_version(&install_dir).unwrap_or(remote);
    out("Completed.");
    out(&format!("UPDATE BRANCH: {label}"));
    out(&format!("LATEST AND LOCAL VERSION: {new_local}"));
    0
}

fn cmd_load(cfg: &Config, zip_path: &str) -> i32 {
    if !is_local_branch(&config::get_branch(cfg)) {
        out("Currently in Cloud Mode. Enter **oua change mode Local** to switch. ");
        return 0;
    }
    let resolved = if zip_path.is_empty() { PathBuf::new() } else { resolve_path(zip_path) };
    let zip_ok = !resolved.as_os_str().is_empty() && resolved.is_file();
    let install_dir = cfg.install_dir.clone().filter(|d| !d.is_empty());
    if !zip_ok || install_dir.is_none() {
        out("Invalid path. Pelase chek files. ");
        return 1;
    }
    let install_dir = install_dir.unwrap();
    logger::info(&format!("CLI 本地导入: {} -> {install_dir}", resolved.display()));
    let mut prog = Progress::new();
    let result = zip::extract_and_validate_zip(&resolved, Path::new(&install_dir), |p, msg| {
        prog.render(p, msg);
    });
    prog.finish();
    if let Err(e) = result {
        out(&format!("Failed: {e}"));
        return 1;
    }
    let local = version_service::get_local_version(&install_dir).unwrap_or_else(|| "Unknown".to_string());
    out("Completed.");
    out(&format!("UPDATE BRANCH: {}", branch_label(&config::get_branch(cfg))));
    out(&format!("LOCAL VERSION: {local}"));
    0
}

fn cmd_change_branch(cfg: &mut Config, branch_name: &str) -> i32 {
    let Some(branch) = resolve_branch_name(branch_name) else {
        out("Invalid branch. Enter LTS, Release or Beta.");
        return 1;
    };
    let install_dir = cfg.install_dir.clone().filter(|d| !d.is_empty());
    let Some(install_dir) = install_dir else {
        out("Invalid path. Pelase chek files. ");
        return 1;
    };
    logger::info(&format!("CLI 切换分支: {branch}"));
    config::set_branch(cfg, branch);
    let snapshot = cfg.clone();
    let mut prog = Progress::new();
    let result = update::switch_branch(&snapshot, &install_dir, branch, &mut |p, msg| {
        prog.render(p, msg);
    });
    prog.finish();
    if let Err(e) = result {
        out(&format!("Failed: {e}"));
        return 1;
    }
    out("Completed.");
    out(&format!("UPDATE BRANCH: {}", branch_label(branch)));
    0
}

fn cmd_change_mode(cfg: &mut Config, mode_name: &str) -> i32 {
    match mode_name.trim().to_lowercase().as_str() {
        "local" => {
            config::set_branch(cfg, "local");
            logger::info("CLI 切换到本地模式");
            out("Completed.");
            out("UPDATE MODE: Local");
            0
        }
        "cloud" => {
            let cloud = config::get_cloud_branch(cfg);
            config::set_branch(cfg, &cloud);
            logger::info(&format!("CLI 切换到云端模式: {cloud}"));
            out("Completed.");
            out("UPDATE MODE: Cloud");
            0
        }
        _ => {
            out("Invalid mode. Enter Cloud or Local.");
            1
        }
    }
}

fn cmd_change_dir(cfg: &mut Config, dir_path: &str) -> i32 {
    if dir_path.trim().is_empty() {
        out("Invalid path. Pelase chek files. ");
        return 1;
    }
    let resolved = resolve_path(dir_path);
    if resolved.exists() {
        if !resolved.is_dir() {
            out("Invalid path. Pelase chek files. ");
            return 1;
        }
        let structure = folder::check_folder_structure(&resolved);
        if structure != "empty" && structure != "valid" {
            out("Invalid path. Pelase chek files. ");
            return 1;
        }
    } else if fs::create_dir_all(&resolved).is_err() {
        out("Invalid path. Pelase chek files. ");
        return 1;
    }
    if !folder::has_write_permission(&resolved) {
        out("Invalid path. Pelase chek files. ");
        return 1;
    }
    let resolved_str = resolved.to_string_lossy().to_string();
    config::set_install_dir(cfg, &resolved_str);
    logger::info(&format!("CLI 更换安装目录: {resolved_str}"));
    out("Completed.");
    out(&format!("DIRECTORY: {resolved_str}"));
    0
}

fn cmd_setting(cfg: &mut Config, tokens: &[String]) -> i32 {
    let t: Vec<String> = tokens.to_vec();
    let low: Vec<String> = t.iter().map(|s| s.to_lowercase()).collect();
    let l = |i: usize| low.get(i).map(|s| s.as_str()).unwrap_or("");
    let v = |i: usize| t.get(i).map(|s| s.as_str()).unwrap_or("");

    if l(0) == "start" && l(1) == "on" && l(2) == "boot" {
        let Some(flag) = parse_bool(v(3)) else {
            out("Invalid value. Enter true or false.");
            return 1;
        };
        cfg.startup.launch_on_boot = flag;
        config::save_config(cfg);
        out("Completed.");
        return 0;
    }
    if l(0) == "mini" && l(1) == "to" && l(2) == "tray" {
        let Some(flag) = parse_bool(v(3)) else {
            out("Invalid value. Enter true or false.");
            return 1;
        };
        cfg.startup.minimize_to_tray = flag;
        if !flag {
            cfg.startup.lightweight_mode = false;
            cfg.hotkey.enabled = false;
        }
        config::save_config(cfg);
        out("Completed.");
        return 0;
    }
    if l(0) == "auto" && l(1) == "update" {
        let Some(flag) = parse_bool(v(2)) else {
            out("Invalid value. Enter true or false.");
            return 1;
        };
        cfg.startup.auto_update = flag;
        config::save_config(cfg);
        out("Completed.");
        return 0;
    }
    if l(0) == "lite" && l(1) == "mode" {
        let Some(flag) = parse_bool(v(2)) else {
            out("Invalid value. Enter true or false.");
            return 1;
        };
        if !cfg.startup.minimize_to_tray {
            out("Failed. Enter **oua setting mini to tray** and retry. ");
            return 1;
        }
        cfg.startup.lightweight_mode = flag;
        config::save_config(cfg);
        out("Completed.");
        return 0;
    }
    if l(0) == "hotkey" && l(1) == "open" && l(2) == "as" {
        if !cfg.hotkey.enabled {
            out("Failed. Enter **oua setting hotkey** and retry. ");
            return 1;
        }
        let raw = t[3.min(t.len())..].join("+");
        let Some(accelerator) = normalize_hotkey(&raw) else {
            out("Invalid hotkey. Enter a combination such as ctrl+alt+o.");
            return 1;
        };
        cfg.hotkey.open_window = accelerator;
        config::save_config(cfg);
        out("Completed.");
        return 0;
    }
    if l(0) == "hotkey" {
        let Some(flag) = parse_bool(v(1)) else {
            out("Invalid value. Enter true or false.");
            return 1;
        };
        if !cfg.startup.minimize_to_tray {
            out("Failed. Enter **oua setting mini to tray** and retry. ");
            return 1;
        }
        cfg.hotkey.enabled = flag;
        config::save_config(cfg);
        out("Completed.");
        return 0;
    }
    out("Unknown setting. Enter **oua setting** to see available options.");
    1
}

fn cmd_delete(cfg: &Config, rest: &[String]) -> i32 {
    let answer = rest.iter().find(|a| a.trim().eq_ignore_ascii_case("y") || a.trim().eq_ignore_ascii_case("n"));
    let confirmed = if let Some(a) = answer {
        a.trim().eq_ignore_ascii_case("y")
    } else if std::io::stdin().is_terminal() {
        print!("You are about to uninstall OOOInterface. Please confirm again.(Y/N)");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        line.trim().to_lowercase().starts_with('y')
    } else {
        out("You are about to uninstall OOOInterface. Please confirm again.(Y/N)");
        out("(No interactive terminal detected. Run \"oua delete Y\" to confirm.)");
        return 0;
    };
    if !confirmed {
        out("Canceled. ");
        return 0;
    }
    logger::info("CLI 卸载 OOOInterface");
    app_service::remove_install_dir(cfg);
    app_service::clean_user_data();
    out("Completed. ");
    0
}

fn cmd_gateway(cfg: &mut Config, args: &[String]) -> i32 {
    let sub = args.get(0).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    match sub.as_str() {
        "start" => {
            cfg.accessibility.enabled = true;
            config::save_config(cfg);
            logger::info("CLI 开启可访问性");
            out("Completed.");
            out(&format!("127.0.0.1:{}", cfg.accessibility.port));
            0
        }
        "close" => {
            cfg.accessibility.enabled = false;
            config::save_config(cfg);
            logger::info("CLI 关闭可访问性");
            out("Completed.");
            out(&format!("127.0.0.1:{}", cfg.accessibility.port));
            0
        }
        "port" => {
            let Some(port) = args.get(1).and_then(|s| parse_port(s)) else {
                out("Invalid port number");
                return 1;
            };
            cfg.accessibility.port = port;
            config::save_config(cfg);
            logger::info(&format!("CLI 修改可访问性端口: {port}"));
            out("Completed.");
            out(&format!("127.0.0.1:{}", cfg.accessibility.port));
            0
        }
        "ooo" => {
            let Some(flag) = args.get(1).and_then(|s| parse_bool(s)) else {
                out("Invalid value. Enter true or false.");
                return 1;
            };
            cfg.accessibility.interface_access = flag;
            config::save_config(cfg);
            logger::info(&format!("CLI OOOInterface 访问: {flag}"));
            out("Completed.");
            0
        }
        "ext" => {
            let second = args.get(1).map(|s| s.trim().to_lowercase()).unwrap_or_default();
            if second == "token" {
                let token = args.get(2).map(|s| s.trim().to_string()).unwrap_or_default();
                if token.is_empty() {
                    out("Invalid port number");
                    return 1;
                }
                cfg.accessibility.token = Some(token);
                config::save_config(cfg);
            } else {
                let Some(flag) = args.get(1).and_then(|s| parse_bool(s)) else {
                    out("Invalid value. Enter true or false.");
                    return 1;
                };
                cfg.accessibility.allow_external = flag;
                config::save_config(cfg);
            }
            logger::info("CLI 修改外部访问配置");
            out("Completed.");
            out(&local_ipv4(cfg.accessibility.port));
            0
        }
        _ => {
            out("Unknown gateway command. Enter oua gateway start|close|port|ooo|ext.");
            1
        }
    }
}

fn help_text() -> Vec<&'static str> {
    vec![
        "",
        "OUA - OOOInterface Update Assistant CLI",
        "Usage: oua <command> [args]   (run \"oua cli\" anytime to show this tutorial)",
        "============================================================",
        "",
        "[ VERSION ]",
        "",
        "  oua update",
        "      Check version info.",
        "      Cloud Mode : prints",
        "                     UPDATE BRANCH: <LTS|Release|Beta>",
        "                     LATEST VERSION: <cloud version>",
        "                     LOCAL VERSION: <local version>",
        "                   and, if the cloud version is newer,",
        "                     New version availabel. Enter **oua upgrade** to install.",
        "      Local Mode : Currently in Local Mode. Enter **oua change mode Cloud** to switch.",
        "",
        "  oua upgrade",
        "      Download and install the newest version (Cloud Mode only).",
        "      Only downloads when a newer version is available (run \"oua update\" first).",
        "      Shows a progress bar, then prints",
        "                     Completed.",
        "                     UPDATE BRANCH: <branch>",
        "                     LATEST AND LOCAL VERSION: <version>",
        "      If no newer version is found:",
        "                     Failed to load version list. Please try again.",
        "",
        "  oua load <zip path>",
        "      Import a local ZIP package (Local Mode only).",
        "      Prints Completed. / UPDATE BRANCH: / LOCAL VERSION:",
        "      In Cloud Mode: Currently in Cloud Mode. Enter **oua change mode Local** to switch.",
        "",
        "[ MODE & BRANCH ]",
        "",
        "  oua change mode <Cloud|Local>",
        "      Switch between Cloud Mode and Local Mode.",
        "      Cloud reuses the last cloud branch; Local waits for \"oua load\".",
        "      Prints Completed. / UPDATE MODE: <Cloud|Local>",
        "",
        "  oua change branch <LTS|Release|Beta>",
        "      Switch cloud branch and download that branch over the install dir.",
        "      Prints Completed. / UPDATE BRANCH: <branch>",
        "",
        "  oua change dir <path>",
        "      Change the install directory. The folder must be empty or a valid",
        "      OOOInterface folder, otherwise: Invalid path. Pelase chek files.",
        "      Prints Completed. / DIRECTORY: <path>",
        "",
        "[ SETTINGS ]  (value is true or false)",
        "",
        "  oua setting start on boot <true|false>     Launch on boot",
        "  oua setting mini to tray  <true|false>     Minimize to tray",
        "  oua setting auto update   <true|false>     Auto update",
        "  oua setting lite mode     <true|false>     Lightweight mode",
        "        Requires \"mini to tray\"; otherwise:",
        "        Failed. Enter **oua setting mini to tray** and retry.",
        "  oua setting hotkey        <true|false>     Hotkey switch",
        "        Requires \"mini to tray\"; otherwise:",
        "        Failed. Enter **oua setting mini to tray** and retry.",
        "  oua setting hotkey open as <combination>   Custom hotkey",
        "        combo uses \"+\" of ctrl(=control=^), alt(=cmd=command), shift",
        "        e.g.  oua setting hotkey open as ctrl+alt+o",
        "        Requires the hotkey switch on; otherwise:",
        "        Failed. Enter **oua setting hotkey** and retry.",
        "",
        "[ DELETE ]",
        "",
        "  oua delete",
        "      Uninstall OOOInterface after confirmation:",
        "        You are about to uninstall OOOInterface. Please confirm again.(Y/N)",
        "      Y -> Completed.    N -> Canceled.",
        "      Non-interactive shells: run \"oua delete Y\" to confirm.",
        "",
        "[ GATEWAY ]  (accessibility service)",
        "",
        "  oua gateway start            Enable   -> Completed. / 127.0.0.1:<port>",
        "  oua gateway close            Disable  -> Completed. / 127.0.0.1:<port>",
        "  oua gateway port <number>    Set port -> Completed. / 127.0.0.1:<port>",
        "                               invalid  -> Invalid port number",
        "  oua gateway ooo <true|false> OOOInterface access -> Completed.",
        "  oua gateway ext <true|false> External access -> Completed. / <lan-ip>:<port>",
        "  oua gateway ext token <value> Set external token -> Completed. / <lan-ip>:<port>",
        "",
        "[ EXAMPLES ]",
        "",
        "  oua update                       Check whether an update exists",
        "  oua upgrade                      Install the detected update",
        "  oua change mode Local            Switch to Local Mode",
        "  oua load \"D:\\pkg\\OOO.zip\"        Import a local ZIP",
        "  oua change branch Beta           Switch to the Beta branch",
        "  oua setting auto update true     Enable auto update",
        "  oua setting hotkey open as ctrl+alt+o",
        "  oua delete Y                     Uninstall without prompting",
        "",
        "Exit code: 0 = success, 1 = failure.",
        "",
    ]
}

fn print_help() {
    for line in help_text() {
        out(line);
    }
}

/// 是否为 CLI 调用：只看第一个参数，`-` 开头的内部启动标志不算。
pub fn is_cli_invocation(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return true;
    }
    match args.get(1) {
        None => false,
        Some(first) => !first.starts_with('-'),
    }
}

/// 在创建任何窗口前执行 CLI；返回 Some(退出码) 表示应直接退出。
pub fn run_if_cli(args: &[String]) -> Option<i32> {
    if !is_cli_invocation(args) {
        return None;
    }
    logger::init_logger(&paths::log_dir());
    logger::set_console_enabled(false);
    let mut cfg = config::load_config_from_disk();
    let filtered: Vec<String> = args
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with('-') || false)
        .cloned()
        .collect();
    // 注意：上面过滤与 Electron 版一致——去掉所有以 - 开头的 token，
    // 但 `setting hotkey open as ctrl+alt+o` 这类值不以 - 开头，会保留。
    let command = filtered.get(0).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    let rest: Vec<String> = filtered.iter().skip(1).cloned().collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return Some(0);
    }

    let code = match command.as_str() {
        "update" => cmd_update(&cfg),
        "upgrade" => cmd_upgrade(&mut cfg),
        "load" => cmd_load(&cfg, &rest.join(" ")),
        "change" => {
            let sub = rest.get(0).map(|s| s.trim().to_lowercase()).unwrap_or_default();
            match sub.as_str() {
                "branch" => cmd_change_branch(&mut cfg, &rest[1..].join(" ")),
                "mode" => cmd_change_mode(&mut cfg, rest.get(1).map(|s| s.as_str()).unwrap_or("")),
                "dir" => cmd_change_dir(&mut cfg, &rest[1..].join(" ")),
                _ => {
                    out("Unknown change command. Enter oua change branch|mode|dir.");
                    1
                }
            }
        }
        "setting" => cmd_setting(&mut cfg, &rest),
        "delete" => cmd_delete(&cfg, &rest),
        "gateway" => cmd_gateway(&mut cfg, &rest),
        "help" | "cli" | "tutorial" => {
            print_help();
            0
        }
        other => {
            print_help();
            if other.is_empty() { 0 } else { 1 }
        }
    };
    Some(code)
}
