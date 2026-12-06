//! Homebrew discovery and application detection. No sudo, no shell.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::catalog::App;
use crate::paths;

const HOMEBREW_CANDIDATES: &[&str] = &[
    "/opt/homebrew/bin/brew",
    "/usr/local/bin/brew",
    "/home/linuxbrew/.linuxbrew/bin/brew",
];

#[derive(Debug)]
pub struct BrewError(pub String);

impl std::fmt::Display for BrewError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl std::error::Error for BrewError {}

#[derive(Debug, Default)]
pub struct Brew {
    pub executable: Option<PathBuf>,
    formulae: RefCell<Option<HashSet<String>>>,
    casks: RefCell<Option<HashSet<String>>>,
}

impl Brew {
    pub fn new() -> Self {
        Self {
            executable: Self::detect(),
            ..Self::default()
        }
    }

    pub fn with_executable(executable: PathBuf) -> Self {
        Self {
            executable: Some(executable),
            ..Self::default()
        }
    }

    pub fn detect() -> Option<PathBuf> {
        if let Some(found) = which("brew") {
            return Some(found);
        }
        HOMEBREW_CANDIDATES
            .iter()
            .map(PathBuf::from)
            .find(|candidate| is_executable(candidate))
    }

    pub fn available(&self) -> bool {
        self.executable.is_some()
    }

    pub fn prefix(&self) -> PathBuf {
        self.executable
            .as_ref()
            .and_then(|path| path.parent().and_then(Path::parent))
            .unwrap_or_else(|| Path::new(""))
            .to_path_buf()
    }

    fn list(&self, kind: &str) -> HashSet<String> {
        let Some(executable) = &self.executable else {
            return HashSet::new();
        };
        let flag = if kind == "formula" {
            "--formula"
        } else {
            "--cask"
        };
        match run_capture(executable, &["list", flag, "-1"]) {
            Ok((true, stdout)) => stdout
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect(),
            _ => HashSet::new(),
        }
    }

    pub fn formulae(&self) -> HashSet<String> {
        if self.formulae.borrow().is_none() {
            let listed = self.list("formula");
            *self.formulae.borrow_mut() = Some(listed);
        }
        self.formulae.borrow().clone().unwrap_or_default()
    }

    pub fn casks(&self) -> HashSet<String> {
        if self.casks.borrow().is_none() {
            let listed = self.list("cask");
            *self.casks.borrow_mut() = Some(listed);
        }
        self.casks.borrow().clone().unwrap_or_default()
    }

    pub fn has_formula(&self, name: &str) -> bool {
        self.formulae().contains(name)
    }

    pub fn has_cask(&self, name: &str) -> bool {
        self.casks().contains(name)
    }

    pub fn outdated(&self, names: &[String]) -> Vec<String> {
        let Some(executable) = &self.executable else {
            return Vec::new();
        };
        let Ok((success, stdout)) = run_capture(executable, &["outdated", "--formula", "-1"])
        else {
            return Vec::new();
        };
        if !success {
            return Vec::new();
        }
        let available: HashSet<&str> = stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let mut result: Vec<String> = names
            .iter()
            .filter(|name| available.contains(name.as_str()))
            .cloned()
            .collect();
        result.sort();
        result
    }

    pub fn install_formulae(&self, packages: &[String], dry_run: bool) -> Result<(), BrewError> {
        if packages.is_empty() {
            return Ok(());
        }
        let executable = self
            .executable
            .as_ref()
            .ok_or_else(|| BrewError("Homebrew is not installed".into()))?;
        let mut command = vec![
            executable.display().to_string(),
            "install".to_string(),
            "--formula".to_string(),
        ];
        command.extend(packages.iter().cloned());
        self.execute(&command, dry_run)
    }

    pub fn install_casks(&self, packages: &[String], dry_run: bool) -> Result<(), BrewError> {
        if packages.is_empty() {
            return Ok(());
        }
        let executable = self
            .executable
            .as_ref()
            .ok_or_else(|| BrewError("Homebrew is not installed".into()))?;
        let mut command = vec![
            executable.display().to_string(),
            "install".to_string(),
            "--cask".to_string(),
        ];
        command.extend(packages.iter().cloned());
        self.execute(&command, dry_run)
    }

    pub fn upgrade(
        &self,
        packages: &[String],
        casks: bool,
        dry_run: bool,
    ) -> Result<(), BrewError> {
        if packages.is_empty() {
            return Ok(());
        }
        let executable = self
            .executable
            .as_ref()
            .ok_or_else(|| BrewError("Homebrew is not installed".into()))?;
        let mut command = vec![executable.display().to_string(), "upgrade".to_string()];
        if casks {
            command.push("--cask".to_string());
        }
        command.extend(packages.iter().cloned());
        self.execute(&command, dry_run)
    }

    pub fn update_index(&self, dry_run: bool) -> Result<(), BrewError> {
        let executable = self
            .executable
            .as_ref()
            .ok_or_else(|| BrewError("Homebrew is not installed".into()))?;
        self.execute(
            &[executable.display().to_string(), "update".to_string()],
            dry_run,
        )
    }

    fn execute(&self, command: &[String], dry_run: bool) -> Result<(), BrewError> {
        if dry_run {
            println!("  $ {}", command.join(" "));
            return Ok(());
        }
        let mut process = Command::new(&command[0]);
        process
            .args(&command[1..])
            .env("HOMEBREW_NO_ENV_HINTS", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        let status = process
            .status()
            .map_err(|error| BrewError(format!("failed to run {}: {error}", command[0])))?;
        if !status.success() {
            return Err(BrewError(format!(
                "Command failed ({}): {}",
                status.code().unwrap_or(-1),
                command.join(" ")
            )));
        }
        *self.formulae.borrow_mut() = None;
        *self.casks.borrow_mut() = None;
        Ok(())
    }
}

pub fn which(command: &str) -> Option<PathBuf> {
    if command.contains('/') {
        let path = PathBuf::from(command);
        return if path.is_file() { Some(path) } else { None };
    }
    if let Ok(path) = std::env::var("PATH") {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join(command);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    let candidate = paths::home_dir().join(".local/bin").join(command);
    if is_executable(&candidate) {
        return Some(candidate);
    }
    None
}

pub fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.is_file()
            && path
                .metadata()
                .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

pub fn is_installed(app: &App, brew: Option<&Brew>) -> bool {
    if !app.command.is_empty() && which(&app.command).is_some() {
        return true;
    }
    for candidate in app.detect_paths() {
        if Path::new(&candidate).exists() {
            return true;
        }
    }
    if let Some(brew) = brew {
        if app.kind == "formula" && brew.has_formula(&app.package) {
            return true;
        }
        if app.kind == "cask" && brew.has_cask(&app.package) {
            return true;
        }
    }
    false
}

pub fn installer_available(app: &App, brew: Option<&Brew>, npm_available: Option<bool>) -> bool {
    match app.kind.as_str() {
        "manual" => false,
        "formula" | "cask" => brew.map(Brew::available).unwrap_or(false),
        "npm" => npm_available.unwrap_or_else(|| which("npm").is_some()),
        _ => false,
    }
}

pub fn install_command(app: &App) -> String {
    if app.kind == "manual" {
        if app.url.is_empty() {
            "see vendor documentation".to_string()
        } else {
            format!("see {}", app.url)
        }
    } else {
        app.install_command()
    }
}

pub fn brew_version(brew: &Brew) -> String {
    let Some(executable) = &brew.executable else {
        return String::new();
    };
    match run_capture(executable, &["--version"]) {
        Ok((true, stdout)) => stdout.lines().next().unwrap_or("").to_string(),
        _ => String::new(),
    }
}

pub fn command_output(program: &str, args: &[&str]) -> String {
    match run_capture(Path::new(program), args) {
        Ok((true, stdout)) => stdout.trim().to_string(),
        _ => String::new(),
    }
}

pub fn gh_authenticated() -> Option<bool> {
    which("gh")?;
    match run_capture(Path::new("gh"), &["auth", "status"]) {
        Ok((true, _)) => Some(true),
        Ok((false, _)) => Some(false),
        Err(_) => Some(false),
    }
}

/// Run a command, capturing stdout. Returns `(success, stdout)`.
pub fn run_capture(program: &Path, args: &[&str]) -> std::io::Result<(bool, String)> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_finds_git_on_macos() {
        if cfg!(target_os = "macos") {
            assert!(which("git").is_some());
        }
    }

    #[test]
    fn missing_command_is_none() {
        assert!(which("definitely-not-a-real-command-xyz").is_none());
    }

    #[test]
    fn brew_can_be_constructed_without_homebrew() {
        let brew = Brew::default();
        if brew.available() {
            assert!(!brew.prefix().as_os_str().is_empty());
        }
    }
}
