//! Idempotent installer orchestration.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use crate::backup::{apply_shell_block, link_path, BackupSession, LinkResult};
use crate::brew::{self, Brew, BrewError};
use crate::config::{Config, LoadOptions};
use crate::paths::Paths;
use crate::state::{self, load_state};
use crate::ui::{self, Style};
use crate::VERSION;

pub const MANAGED_TARGETS: &[(&str, &str)] = &[
    (".config/starship.toml", "dotfiles/starship/starship.toml"),
    (".tmux.conf", "dotfiles/tmux/tmux.conf"),
    (".config/ghostty/config", "dotfiles/ghostty/config"),
    (
        ".config/workmux/config.yaml",
        "dotfiles/workmux/config.yaml",
    ),
    (".config/atuin/config.toml", "dotfiles/atuin/config.toml"),
    (".config/sesh/sesh.toml", "dotfiles/sesh/sesh.toml"),
];

#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub tier: Option<String>,
    pub dry_run: bool,
    pub install_homebrew: bool,
    pub yes: bool,
    pub root: Option<PathBuf>,
}

pub struct Installer {
    pub paths: Paths,
    pub dry_run: bool,
    pub install_homebrew: bool,
    pub yes: bool,
    pub config: Config,
    pub brew: Brew,
    pub session: BackupSession,
    pub warnings: Vec<String>,
    pub style: Style,
}

impl Installer {
    pub fn new(options: InstallOptions) -> Result<Self, Box<dyn std::error::Error>> {
        let mut paths = Paths::resolve();
        if let Some(root) = options.root {
            paths.repo = root;
        }
        paths.ensure()?;
        let config = Config::load(LoadOptions {
            root: Some(paths.repo.clone()),
            profile: options.tier,
            user_path: None,
        })?;
        let session = BackupSession::new(&paths, "install", options.dry_run);
        Ok(Self {
            paths,
            dry_run: options.dry_run,
            install_homebrew: options.install_homebrew,
            yes: options.yes,
            config,
            brew: Brew::new(),
            session,
            warnings: Vec::new(),
            style: Style::detect(),
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.banner();
        self.preflight();
        self.install_apps();
        self.link_dotfiles()?;
        self.setup_shell()?;
        self.install_tmux_plugins();
        self.link_cli()?;
        self.ensure_user_config()?;
        let backup_dir = self.session.finish()?;
        self.write_state(backup_dir.as_deref())?;
        self.summary(backup_dir.as_deref());
        Ok(())
    }

    fn banner(&self) {
        ui::say("");
        ui::say(&format!("  .Bat {VERSION}"));
        ui::say("  Your tools. Your workflow. Your universe.");
        ui::rule(&self.style, 66);
        ui::info(&self.style, &format!("Tier: {}", self.config.tier()));
        ui::info(
            &self.style,
            &format!(
                "Root: {}",
                ui::display_path(&self.paths.repo, &self.paths.home)
            ),
        );
        if self.dry_run {
            ui::warn(
                &self.style,
                "Dry run: no files, symlinks, or packages will be changed",
            );
        }
        ui::say("");
    }

    fn preflight(&mut self) {
        ui::step(&self.style, "Preflight");
        if !self.brew.available() {
            ui::warn(&self.style, "Homebrew was not found");
            if self.install_homebrew {
                if self.dry_run {
                    ui::info(
                        &self.style,
                        "Would review Homebrew installation instructions at https://brew.sh",
                    );
                } else {
                    ui::warn(
                        &self.style,
                        "Automatic Homebrew installation is disabled: .Bat never executes a downloaded installer script.",
                    );
                    ui::info(
                        &self.style,
                        "Install Homebrew yourself from https://brew.sh, then rerun install.",
                    );
                    self.warnings.push("Homebrew is not installed".to_string());
                }
            } else {
                ui::info(&self.style, "Install Homebrew: https://brew.sh");
                ui::info(
                    &self.style,
                    "Or rerun with --install-homebrew to review the official instructions",
                );
            }
        } else {
            ui::ok(
                &self.style,
                &format!(
                    "Homebrew: {}",
                    self.brew.executable.as_ref().unwrap().display()
                ),
            );
        }

        if brew::which("git").is_some() {
            ui::ok(
                &self.style,
                &format!("Git: {}", brew::command_output("git", &["--version"])),
            );
        } else {
            ui::warn(&self.style, "Git is not on PATH");
        }
        ui::say("");
    }

    fn install_apps(&mut self) {
        ui::step(&self.style, "Applications");
        let enabled: Vec<_> = self.config.enabled_apps().into_iter().cloned().collect();
        let mut formulae = Vec::new();
        let mut casks = Vec::new();
        let mut npm_packages = Vec::new();
        let npm_available = brew::which("npm").is_some();

        for app in &enabled {
            if brew::is_installed(app, Some(&self.brew)) {
                ui::ok(&self.style, &format!("{}: present", app.name));
                continue;
            }
            match app.kind.as_str() {
                "manual" => {
                    ui::warn(
                        &self.style,
                        &format!("{}: manual install required ({})", app.name, app.url),
                    );
                    self.warnings
                        .push(format!("{} requires manual installation", app.name));
                }
                "formula" | "cask" if !self.brew.available() => {
                    ui::warn(
                        &self.style,
                        &format!("{}: skipped (Homebrew unavailable)", app.name),
                    );
                    self.warnings.push(format!(
                        "{} skipped because Homebrew is unavailable",
                        app.name
                    ));
                }
                "npm" if !npm_available => {
                    ui::warn(
                        &self.style,
                        &format!("{}: skipped (npm unavailable)", app.name),
                    );
                    self.warnings
                        .push(format!("{} skipped because npm is unavailable", app.name));
                }
                "formula" => {
                    ui::info(
                        &self.style,
                        &format!("{}: will install via formula", app.name),
                    );
                    formulae.push(app.package.clone());
                }
                "cask" => {
                    ui::info(&self.style, &format!("{}: will install via cask", app.name));
                    casks.push(app.package.clone());
                }
                "npm" => {
                    ui::info(&self.style, &format!("{}: will install via npm", app.name));
                    npm_packages.push(app.package.clone());
                }
                _ => {}
            }
        }

        if !formulae.is_empty() {
            ui::step(&self.style, "Installing Homebrew formulae");
            match self.brew.install_formulae(&formulae, self.dry_run) {
                Ok(()) => {
                    for package in &formulae {
                        ui::ok(&self.style, package);
                    }
                }
                Err(BrewError(message)) => {
                    ui::fail(&self.style, &message);
                    self.warnings.push(message);
                }
            }
        }
        if !casks.is_empty() {
            ui::step(&self.style, "Installing Homebrew casks");
            match self.brew.install_casks(&casks, self.dry_run) {
                Ok(()) => {
                    for package in &casks {
                        ui::ok(&self.style, package);
                    }
                }
                Err(BrewError(message)) => {
                    ui::fail(&self.style, &message);
                    self.warnings.push(message);
                }
            }
        }
        if !npm_packages.is_empty() {
            ui::step(&self.style, "Installing npm packages");
            for package in &npm_packages {
                let command = ["npm", "install", "-g", "--ignore-scripts", package.as_str()];
                if self.dry_run {
                    ui::info(&self.style, &format!("$ {}", command.join(" ")));
                    continue;
                }
                let status = Command::new("npm")
                    .args(command)
                    .stdin(Stdio::inherit())
                    .stdout(Stdio::inherit())
                    .stderr(Stdio::inherit())
                    .status();
                match status {
                    Ok(status) if status.success() => ui::ok(&self.style, package),
                    _ => {
                        ui::warn(&self.style, &format!("Failed to install {package}"));
                        self.warnings
                            .push(format!("npm install failed for {package}"));
                    }
                }
            }
        }
        ui::say("");
    }

    fn link_dotfiles(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        ui::step(&self.style, "Dotfiles");
        for (destination_rel, source_rel) in MANAGED_TARGETS {
            let mut source = self.paths.repo.join(source_rel);
            if *destination_rel == ".config/starship.toml" {
                let themed = self
                    .paths
                    .repo
                    .join("dotfiles/starship/themes")
                    .join(format!("{}.toml", self.config.theme()));
                if themed.is_file() {
                    source = themed;
                }
            }
            let destination = self.paths.home.join(destination_rel);
            if !source.exists() {
                ui::warn(&self.style, &format!("Missing source: {source_rel}"));
                continue;
            }
            match link_path(&source, &destination, &mut self.session, self.dry_run) {
                Ok(LinkResult::Unchanged) => {
                    ui::ok(&self.style, &format!("{destination_rel}: up to date"))
                }
                Ok(LinkResult::Planned) => {
                    ui::info(&self.style, &format!("{destination_rel}: would link"))
                }
                Ok(LinkResult::Linked) => {
                    ui::ok(&self.style, &format!("{destination_rel}: linked"))
                }
                Err(error) => {
                    ui::warn(
                        &self.style,
                        &format!("Could not link {destination_rel}: {error}"),
                    );
                    self.warnings
                        .push(format!("link failed for {destination_rel}"));
                }
            }
        }
        self.link_neovim()?;
        ui::say("");
        Ok(())
    }

    fn link_neovim(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.config.nvim_profile() == "lazyvim" {
            ui::info(
                &self.style,
                "Neovim profile: lazyvim (managed by user/LazyVim starter; .Bat will not overwrite ~/.config/nvim)",
            );
            return Ok(());
        }
        let source = self.paths.repo.join("dotfiles/nvim");
        let destination = self.paths.home.join(".config/nvim");
        match link_path(&source, &destination, &mut self.session, self.dry_run)? {
            LinkResult::Unchanged => ui::ok(&self.style, "~/.config/nvim: up to date"),
            LinkResult::Planned => ui::info(&self.style, "~/.config/nvim: would link"),
            LinkResult::Linked => ui::ok(&self.style, "~/.config/nvim: linked"),
        }
        Ok(())
    }

    fn setup_shell(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        ui::step(&self.style, "Shell integration");
        if !self.config.install_flag("shell_block", true) {
            ui::info(&self.style, "Shell block disabled by config");
            ui::say("");
            return Ok(());
        }
        let shell_file = self.paths.home.join(".zshrc");
        let source_file = self.paths.repo.join("dotfiles/zsh/orrery.zsh");
        let result = apply_shell_block(&shell_file, &source_file, &mut self.session, self.dry_run)?;
        match result {
            "unchanged" => ui::ok(&self.style, "~/.zshrc: .Bat block present"),
            "appended" => ui::ok(&self.style, "~/.zshrc: .Bat block appended"),
            _ => ui::ok(&self.style, "~/.zshrc: .Bat block updated"),
        }
        ui::say("");
        Ok(())
    }

    fn install_tmux_plugins(&mut self) {
        if !self.config.install_flag("tmux_plugins", true) || !self.config.enabled("tmux") {
            return;
        }
        ui::step(&self.style, "tmux plugins");
        let tpm_dir = self.paths.home.join(".tmux/plugins/tpm");
        if tpm_dir.is_dir() {
            ui::ok(&self.style, "TPM: present");
        } else if self.dry_run {
            ui::info(
                &self.style,
                &format!(
                    "Would clone TPM to {}",
                    ui::display_path(&tpm_dir, &self.paths.home)
                ),
            );
        } else if brew::which("git").is_some() {
            if let Some(parent) = tpm_dir.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let status = Command::new("git")
                .args([
                    "clone",
                    "--depth=1",
                    "https://github.com/tmux-plugins/tpm",
                    &tpm_dir.display().to_string(),
                ])
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status();
            match status {
                Ok(status) if status.success() => ui::ok(&self.style, "TPM installed"),
                _ => {
                    ui::warn(
                        &self.style,
                        "TPM clone failed; tmux plugins can be installed manually",
                    );
                    self.warnings.push("TPM clone failed".to_string());
                }
            }
        } else {
            ui::warn(&self.style, "git unavailable; cannot install TPM");
        }
        ui::info(
            &self.style,
            "Inside tmux, press prefix + I to install plugins",
        );
        ui::say("");
    }

    fn link_cli(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        ui::step(&self.style, "CLI");
        let bin_source = self.paths.repo.join("bin/dotbat");
        let bin_target = self.paths.bin_dir.join("dotbat");
        fs::create_dir_all(&self.paths.bin_dir)?;
        match link_path(&bin_source, &bin_target, &mut self.session, self.dry_run)? {
            LinkResult::Unchanged => ui::ok(&self.style, "~/.local/bin/dotbat: up to date"),
            LinkResult::Planned => ui::info(&self.style, "~/.local/bin/dotbat: would link"),
            LinkResult::Linked => ui::ok(&self.style, "~/.local/bin/dotbat: linked"),
        }
        ui::say("");
        Ok(())
    }

    fn ensure_user_config(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        ui::step(&self.style, "User config");
        let path = self.paths.user_config();
        if path.exists() {
            ui::ok(
                &self.style,
                &format!("{}: preserved", ui::display_path(&path, &self.paths.home)),
            );
            ui::say("");
            return Ok(());
        }
        let template = self.paths.repo.join("config/orrery.toml");
        if self.dry_run {
            ui::info(
                &self.style,
                &format!("Would create {}", ui::display_path(&path, &self.paths.home)),
            );
            ui::say("");
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(template, &path)?;
        ui::ok(
            &self.style,
            &format!("{}: created", ui::display_path(&path, &self.paths.home)),
        );
        ui::say("");
        Ok(())
    }

    fn write_state(&self, backup_dir: Option<&Path>) -> Result<(), Box<dyn std::error::Error>> {
        if self.dry_run {
            return Ok(());
        }
        let mut value = load_state(&self.paths);
        let object = value.as_object_mut().ok_or("state is not an object")?;
        object.insert("version".to_string(), json!(VERSION));
        object.insert("tier".to_string(), json!(self.config.tier()));
        object.insert(
            "root".to_string(),
            json!(self.paths.repo.display().to_string()),
        );
        object.insert(
            "installed_at".to_string(),
            json!(crate::paths::timestamp_iso()),
        );
        if let Some(backup) = backup_dir {
            object.insert(
                "last_backup".to_string(),
                json!(backup.display().to_string()),
            );
        }
        state::save_state(&value, &self.paths)?;
        Ok(())
    }

    fn summary(&self, backup_dir: Option<&Path>) {
        ui::rule(&self.style, 66);
        if self.dry_run {
            ui::ok(&self.style, "Dry run complete");
        } else {
            ui::ok(&self.style, ".Bat install complete");
        }
        if let Some(backup) = backup_dir {
            ui::info(
                &self.style,
                &format!("Backup: {}", ui::display_path(backup, &self.paths.home)),
            );
        }
        if !self.warnings.is_empty() {
            ui::warn(&self.style, "Warnings:");
            for warning in &self.warnings {
                ui::info(&self.style, &format!("- {warning}"));
            }
        }
        ui::say("");
        ui::info(
            &self.style,
            "Next: open a new terminal, or run: source ~/.zshrc",
        );
        ui::info(&self.style, "Then: dotbat doctor");
        ui::say("");
    }
}

pub fn install(options: InstallOptions) -> Result<(), Box<dyn std::error::Error>> {
    Installer::new(options)?.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_targets_are_relative() {
        for (destination, source) in MANAGED_TARGETS {
            assert!(!destination.starts_with('/'));
            assert!(source.starts_with("dotfiles/"));
        }
    }

    #[test]
    fn backup_module_is_reachable() {
        let _ = crate::backup::START_MARKER;
    }
}
