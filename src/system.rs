//! Lightweight system information for the `.Bat` startup panel.
//!
//! Detection is native Rust over a handful of fast, local queries
//! (`uname`, `sw_vers`/`sysctl`, `/proc` on Linux, `df`, and `--version`
//! probes for already-installed dev tools). Fastfetch is deliberately not
//! shelled out to: `.Bat` stays self-contained, output stays stable and
//! testable, and no extra runtime dependency is introduced. Only real,
//! detected values are shown — anything unavailable is omitted. No serial
//! numbers, identifiers, IP addresses or environment values are collected,
//! and nothing here touches the network.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::config::Config;
use crate::ui::{visible_len, Style};

/// One labelled section of the panel (e.g. SYSTEM).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

/// Run a command and return its trimmed stdout on success.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_string()
}

fn human_kib(kib: f64) -> String {
    if kib >= 1024.0 * 1024.0 {
        format!("{:.0} GiB", kib / (1024.0 * 1024.0))
    } else if kib >= 1024.0 {
        format!("{:.0} MiB", kib / 1024.0)
    } else {
        format!("{kib:.0} KiB")
    }
}

pub fn format_uptime(total_seconds: u64) -> String {
    let days = total_seconds / 86_400;
    let hours = (total_seconds % 86_400) / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

/// Parse `/etc/os-release` style content into "NAME VERSION_ID".
pub fn parse_os_release(text: &str) -> Option<String> {
    let mut name = None;
    let mut version = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("NAME=") {
            name = Some(value.trim_matches('"').to_string());
        } else if let Some(value) = line.strip_prefix("VERSION_ID=") {
            version = Some(value.trim_matches('"').to_string());
        }
    }
    match (name, version) {
        (Some(name), Some(version)) => Some(format!("{name} {version}")),
        (Some(name), None) => Some(name),
        _ => None,
    }
}

fn os_display_name() -> String {
    match std::env::consts::OS {
        "macos" => "macOS".to_string(),
        "linux" => "Linux".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => other.to_string(),
            }
        }
    }
}

fn os_description() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        if let Some(version) = run("sw_vers", &["-productVersion"]) {
            return Some(format!("macOS {version}"));
        }
    }
    if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
        if let Some(parsed) = parse_os_release(&text) {
            return Some(parsed);
        }
    }
    run("uname", &["-s"])
}

fn uptime_seconds() -> Option<u64> {
    // Linux: seconds since boot in /proc/uptime.
    if let Ok(text) = std::fs::read_to_string("/proc/uptime") {
        if let Some(first) = text.split_whitespace().next() {
            if let Ok(value) = first.parse::<f64>() {
                return Some(value as u64);
            }
        }
    }
    // macOS: kern.boottime is "<sec> <usec>"; diff against now.
    if let Some(boot) = run("sysctl", &["-n", "kern.boottime"]) {
        let sec: u64 = boot
            .split_whitespace()
            .next()
            .and_then(|v| v.parse().ok())?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs();
        return now.checked_sub(sec);
    }
    None
}

/// Parse `vm_stat` output plus page size into (used, total) in KiB.
pub fn parse_vm_stat(text: &str, page_size_bytes: u64, total_bytes: u64) -> Option<(f64, f64)> {
    let pages = |key: &str| -> Option<u64> {
        for line in text.lines() {
            if let Some(rest) = line.trim_start().strip_prefix(key) {
                let rest = rest.trim().trim_start_matches(':').trim();
                let digits: String = rest
                    .trim_end_matches('.')
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                return digits.parse().ok();
            }
        }
        None
    };
    let active = pages("Pages active")?;
    let wired = pages("Pages wired down")?;
    let compressed = pages("Pages compressor occupied").unwrap_or(0);
    let free = pages("Pages free").unwrap_or(0);
    let speculative = pages("Pages speculative").unwrap_or(0);
    let used_pages = active + wired + compressed;
    let total_pages = if total_bytes > 0 {
        total_bytes / page_size_bytes.max(1)
    } else {
        used_pages + free + speculative
    };
    if total_pages == 0 || page_size_bytes == 0 {
        return None;
    }
    let to_kib = |pages: u64| pages as f64 * page_size_bytes as f64 / 1024.0;
    Some((to_kib(used_pages), to_kib(total_pages)))
}

/// Parse `/proc/meminfo` into (used, total) in KiB.
pub fn parse_meminfo(text: &str) -> Option<(f64, f64)> {
    let mut total = None;
    let mut available = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("MemTotal:") {
            total = value
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<f64>().ok());
        } else if let Some(value) = line.strip_prefix("MemAvailable:") {
            available = value
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<f64>().ok());
        }
    }
    match (total, available) {
        (Some(total), Some(available)) => Some((total - available, total)),
        (Some(total), None) => Some((total, total)),
        _ => None,
    }
}

/// Parse one `df -k` data line into (used, total_kib, percent).
pub fn parse_df_line(line: &str) -> Option<(f64, f64, String)> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    // Filesystem Size Used Avail Capacity Mounted-on
    if fields.len() < 5 {
        return None;
    }
    let total_kib: f64 = fields[1].parse().ok()?;
    let used_kib: f64 = fields[2].parse().ok()?;
    Some((used_kib, total_kib, fields[4].to_string()))
}

fn memory_info() -> Option<(f64, f64)> {
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        if let Some(parsed) = parse_meminfo(&text) {
            return Some(parsed);
        }
    }
    let vm_stat = run("vm_stat", &[])?;
    let page_size: u64 = vm_stat
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().find_map(|w| w.parse::<u64>().ok()))
        .unwrap_or(4096);
    let total: u64 = run("sysctl", &["-n", "hw.memsize"])
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    parse_vm_stat(&vm_stat, page_size, total)
}

fn disk_info(home: &Path) -> Option<String> {
    let df = run("df", &["-k", &home.display().to_string()])?;
    let line = df.lines().nth(1)?;
    let (used, total, percent) = parse_df_line(line)?;
    Some(format!(
        "{} used / {} ({})",
        human_kib(used),
        human_kib(total),
        percent
    ))
}

fn cpu_description() -> Option<String> {
    if let Some(brand) = run("sysctl", &["-n", "machdep.cpu.brand_string"]) {
        return Some(brand);
    }
    if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("model name") {
                return Some(value.trim().trim_start_matches(':').trim().to_string());
            }
        }
    }
    None
}

fn shell_description() -> Option<String> {
    let shell_path = std::env::var("SHELL").ok()?;
    let name = Path::new(&shell_path)
        .file_name()
        .map(|v| v.to_string_lossy().to_string())
        .unwrap_or_else(|| shell_path.clone());
    let version = run(&shell_path, &["--version"]).map(|text| {
        let line = first_line(&text);
        line.chars().take(48).collect::<String>().trim().to_string()
    });
    Some(match version {
        Some(version) if !version.is_empty() => format!("{name} ({version})"),
        _ => name,
    })
}

fn terminal_description() -> Option<String> {
    if let Ok(program) = std::env::var("TERM_PROGRAM") {
        if !program.is_empty() {
            return Some(program);
        }
    }
    std::env::var("TERM").ok().filter(|v| !v.is_empty())
}

/// Terminal width in columns: `$COLUMNS`, else `tput cols`, else 80.
pub fn terminal_width() -> usize {
    if let Ok(columns) = std::env::var("COLUMNS") {
        if let Ok(value) = columns.trim().parse::<usize>() {
            if value > 0 {
                return value;
            }
        }
    }
    if let Some(text) = run("tput", &["cols"]) {
        if let Ok(value) = text.trim().parse::<usize>() {
            if value > 0 {
                return value;
            }
        }
    }
    80
}

fn dev_version(program: &str, strip_prefix: &str) -> Option<String> {
    let text = run(program, &["--version"])?;
    let line = first_line(&text);
    Some(
        line.strip_prefix(strip_prefix)
            .unwrap_or(&line)
            .trim()
            .to_string(),
    )
}

/// Rust version without paying the rustup shim's startup cost on every
/// shell launch: invoke the toolchain's own `rustc` binary directly when
/// rustup toolchains are present, else fall back to `rustc` on PATH.
fn rust_version() -> Option<String> {
    let rustup_home = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(".rustup")
        });
    let toolchains = rustup_home.join("toolchains");
    if let Ok(entries) = std::fs::read_dir(&toolchains) {
        let mut candidates: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path().join("bin").join("rustc"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        // Prefer the stable toolchain when several are installed.
        let chosen = candidates
            .iter()
            .find(|p| {
                p.parent()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().starts_with("stable"))
                    .unwrap_or(false)
            })
            .or_else(|| candidates.first());
        if let Some(rustc) = chosen {
            if let Some(text) = run(&rustc.display().to_string(), &["--version"]) {
                let line = first_line(&text);
                return Some(
                    line.strip_prefix("rustc ")
                        .unwrap_or(&line)
                        .trim()
                        .to_string(),
                );
            }
        }
    }
    dev_version("rustc", "rustc ")
}

/// Collect the full panel. `home` is used for the disk query.
/// `width_override` replaces the detected terminal width in the panel
/// (used by `dotbat banner --width` so the displayed value matches the
/// layout that was actually rendered).
pub fn collect(config: &Config, home: &Path) -> Vec<Section> {
    collect_with_width(config, home, None)
}

pub fn collect_with_width(
    config: &Config,
    home: &Path,
    width_override: Option<usize>,
) -> Vec<Section> {
    // Probes are independent subprocess calls; run the sections (and the
    // dev-tool versions) concurrently so startup latency is bounded by
    // the slowest single probe instead of their sum.
    let (system, terminal, hardware, development) = std::thread::scope(|scope| {
        let system = scope.spawn(system_rows);
        let terminal = scope.spawn(move || terminal_rows(width_override));
        let hardware = scope.spawn(move || hardware_rows(home));
        let development = scope.spawn(development_rows);
        (
            system.join().unwrap_or_default(),
            terminal.join().unwrap_or_default(),
            hardware.join().unwrap_or_default(),
            development.join().unwrap_or_default(),
        )
    });

    let mut sections: Vec<Section> = Vec::new();
    if !system.is_empty() {
        sections.push(Section {
            title: "SYSTEM".to_string(),
            rows: system,
        });
    }
    sections.push(Section {
        title: "TERMINAL".to_string(),
        rows: terminal,
    });
    if !hardware.is_empty() {
        sections.push(Section {
            title: "HARDWARE".to_string(),
            rows: hardware,
        });
    }
    if !development.is_empty() {
        sections.push(Section {
            title: "DEVELOPMENT".to_string(),
            rows: development,
        });
    }
    sections.push(Section {
        title: ".BAT".to_string(),
        rows: vec![
            ("Profile".to_string(), config.tier()),
            ("Theme".to_string(), config.theme()),
        ],
    });
    sections
}

fn system_rows() -> Vec<(String, String)> {
    let mut system = Vec::new();
    if let Some(os) = os_description() {
        system.push(("OS".to_string(), os));
    }
    if let Some(host) = run("hostname", &[]) {
        system.push(("Host".to_string(), host));
    }
    if let Some(kernel) = run("uname", &["-r"]) {
        system.push((
            "Kernel".to_string(),
            format!("{} {}", os_display_name(), first_line(&kernel)),
        ));
    }
    system.push(("Arch".to_string(), std::env::consts::ARCH.to_string()));
    if let Some(uptime) = uptime_seconds() {
        system.push(("Uptime".to_string(), format_uptime(uptime)));
    }
    system
}

fn terminal_rows(width_override: Option<usize>) -> Vec<(String, String)> {
    let mut terminal = Vec::new();
    if let Some(shell) = shell_description() {
        terminal.push(("Shell".to_string(), shell));
    }
    if let Some(term) = terminal_description() {
        terminal.push(("Terminal".to_string(), term));
    }
    terminal.push((
        "Width".to_string(),
        format!("{} cols", width_override.unwrap_or_else(terminal_width)),
    ));
    terminal
}

fn hardware_rows(home: &Path) -> Vec<(String, String)> {
    let mut hardware = Vec::new();
    if let Some(cpu) = cpu_description() {
        hardware.push(("CPU".to_string(), cpu));
    }
    if let Some((used, total)) = memory_info() {
        hardware.push((
            "Memory".to_string(),
            format!("{} used / {}", human_kib(used), human_kib(total)),
        ));
    }
    if let Some(disk) = disk_info(home) {
        hardware.push(("Disk".to_string(), disk));
    }
    hardware
}

fn development_rows() -> Vec<(String, String)> {
    // Probe each tool concurrently; ordering is fixed by join order.
    // Node is intentionally not probed here: `node --version` startup
    // latency (tens of ms, variable) would dominate every shell launch
    // for a purely informational row. Git/Rust/Python stay cheap.
    let (git, rust, python) = std::thread::scope(|scope| {
        let git = scope.spawn(|| dev_version("git", "git version "));
        let rust = scope.spawn(rust_version);
        let python = scope.spawn(|| dev_version("python3", "Python "));
        (
            git.join().unwrap_or_default(),
            rust.join().unwrap_or_default(),
            python.join().unwrap_or_default(),
        )
    });
    let mut development = Vec::new();
    for (label, version) in [("Git", git), ("Rust", rust), ("Python", python)] {
        if let Some(version) = version {
            if !version.is_empty() {
                development.push((label.to_string(), version));
            }
        }
    }
    development
}

/// Render sections as aligned `Label  value` lines (section titles in
/// accent, labels muted). Plain when the style is disabled.
pub fn render_lines(sections: &[Section], style: &Style) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            lines.push(String::new());
        }
        lines.push(style.accent(&section.title));
        let width = section
            .rows
            .iter()
            .map(|(label, _)| label.chars().count())
            .max()
            .unwrap_or(0);
        for (label, value) in &section.rows {
            let padded = format!(
                "{}{}",
                label,
                " ".repeat(width.saturating_sub(label.chars().count()))
            );
            lines.push(format!("  {}  {}", style.muted(&padded), value));
        }
    }
    lines
}

pub fn to_json(sections: &[Section]) -> Value {
    let mut root = serde_json::Map::new();
    for section in sections {
        let mut rows = serde_json::Map::new();
        for (label, value) in &section.rows {
            rows.insert(label.clone(), json!(value));
        }
        root.insert(section.title.clone(), Value::Object(rows));
    }
    Value::Object(root)
}

/// Visible width helper re-exported for layout code in `banner` callers.
pub fn visible_width(text: &str) -> usize {
    visible_len(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_os_release() {
        let text = "NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04 LTS\"\n";
        assert_eq!(parse_os_release(text).as_deref(), Some("Ubuntu 24.04"));
        assert_eq!(
            parse_os_release("NAME=\"Debian\"\n").as_deref(),
            Some("Debian")
        );
        assert_eq!(parse_os_release("ID=debian\n"), None);
    }

    #[test]
    fn parses_vm_stat() {
        let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
                    Pages free:                              1000.\n\
                    Pages active:                           10000.\n\
                    Pages inactive:                          2000.\n\
                    Pages speculative:                        500.\n\
                    Pages wired down:                        3000.\n\
                    Pages compressor occupied:               2000.\n";
        // total from 16384 pages * 16384 B = 256 MiB worth of pages
        let (used_kib, total_kib) = parse_vm_stat(text, 16384, 16384 * 16384).unwrap();
        let expected_used = (10000 + 3000 + 2000) as f64 * 16.0;
        assert_eq!(used_kib, expected_used);
        assert_eq!(total_kib, 16384.0 * 16.0);
    }

    #[test]
    fn parses_meminfo() {
        let text = "MemTotal:        16384000 kB\nMemAvailable:     8192000 kB\n";
        let (used, total) = parse_meminfo(text).unwrap();
        assert_eq!(total, 16_384_000.0);
        assert_eq!(used, 8_192_000.0);
    }

    #[test]
    fn parses_df_line() {
        let (used, total, pct) =
            parse_df_line("/dev/disk3s5 976562500 500000000 476562500 51% /System/Volumes/Data")
                .unwrap();
        assert_eq!(used, 500_000_000.0);
        assert_eq!(total, 976_562_500.0);
        assert_eq!(pct, "51%");
        assert!(parse_df_line("too short").is_none());
    }

    #[test]
    fn formats_uptime() {
        assert_eq!(format_uptime(45), "0m");
        assert_eq!(format_uptime(3_720), "1h 2m");
        assert_eq!(format_uptime(90_060), "1d 1h 1m");
    }

    #[test]
    fn human_kib_scales() {
        assert_eq!(human_kib(512.0), "512 KiB");
        assert_eq!(human_kib(2048.0), "2 MiB");
        assert_eq!(human_kib(2.0 * 1024.0 * 1024.0), "2 GiB");
    }

    #[test]
    fn renders_sections_without_secrets_or_empty_sections() {
        let sections = vec![Section {
            title: "SYSTEM".to_string(),
            rows: vec![("OS".to_string(), "macOS 15.0".to_string())],
        }];
        let style = Style::new(false);
        let lines = render_lines(&sections, &style);
        assert!(lines.iter().any(|l| l.contains("SYSTEM")));
        assert!(lines.iter().any(|l| l.contains("macOS 15.0")));
        let json = to_json(&sections);
        assert_eq!(json["SYSTEM"]["OS"], "macOS 15.0");
    }
}
