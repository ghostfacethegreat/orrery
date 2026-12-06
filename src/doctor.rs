//! Read-only environment diagnostics.

use std::fs;
use std::path::Path;

use crate::brew::{self, Brew};
use crate::config::{Config, LoadOptions};
use crate::paths::Paths;
use crate::state::load_state;
use crate::ui::{self, Style};
use crate::VERSION;

pub fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let config = Config::load(LoadOptions {
        root: Some(paths.repo.clone()),
        profile: None,
        user_path: None,
    })?;
    let brew = Brew::new();
    let state = load_state(&paths);
    let style = Style::detect();

    ui::say("");
    ui::say(&style.heading(".Bat Doctor"));
    ui::rule(&style, 66);
    row(&style, ".Bat", VERSION);
    row(&style, "macOS", &macos_version());
    row(&style, "Arch", std::env::consts::ARCH);
    row(&style, "Shell", &std::env::var("SHELL").unwrap_or_default());
    row(&style, "Repo", &ui::display_path(&paths.repo, &paths.home));
    row(
        &style,
        "User config",
        &ui::display_path(&paths.user_config(), &paths.home),
    );
    row(
        &style,
        "State",
        &if paths.state_file.exists() {
            ui::display_path(&paths.state_file, &paths.home)
        } else {
            "missing".to_string()
        },
    );
    ui::say("");

    ui::say(&style.heading("Core tools"));
    ui::rule(&style, 66);
    let brew_detail = if brew.available() {
        let version = brew::brew_version(&brew);
        if version.is_empty() {
            brew.executable
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_default()
        } else {
            version
        }
    } else {
        "not found".to_string()
    };
    check(&style, "Homebrew", brew.available(), &brew_detail);
    let git_present = brew::which("git").is_some();
    check(
        &style,
        "git",
        git_present,
        &brew::command_output("git", &["--version"]),
    );
    let gh_present = brew::which("gh").is_some();
    check(
        &style,
        "gh",
        gh_present,
        &brew::command_output("gh", &["--version"]),
    );
    match brew::gh_authenticated() {
        Some(true) => check(&style, "gh auth", true, "authenticated"),
        Some(false) => check(&style, "gh auth", false, "not authenticated"),
        None => check(&style, "gh auth", false, "gh unavailable"),
    }
    let python_present = brew::which("python3").is_some();
    check(
        &style,
        "python3",
        python_present,
        &brew::command_output("python3", &["--version"]),
    );
    check(
        &style,
        "node",
        brew::which("node").is_some(),
        &brew::command_output("node", &["--version"]),
    );
    check(
        &style,
        "zsh",
        brew::which("zsh").is_some(),
        &brew::command_output("zsh", &["--version"]),
    );
    ui::say("");

    ui::say(&style.heading("Enabled applications"));
    ui::rule(&style, 66);
    let mut missing = Vec::new();
    for selection in &config.selections {
        if !selection.enabled {
            continue;
        }
        let app = &selection.app;
        let present = brew::is_installed(app, Some(&brew));
        let detail = if !app.command.is_empty() {
            app.command.clone()
        } else if !app.app_path.is_empty() {
            app.app_path.clone()
        } else {
            app.package.clone()
        };
        check(&style, &app.name, present, &detail);
        if !present {
            missing.push(app.name.clone());
        }
    }
    ui::say("");

    ui::say(&style.heading("Dotfiles"));
    ui::rule(&style, 66);
    let checks = [
        (
            "~/.zshrc block",
            has_shell_block(&paths.home.join(".zshrc")),
        ),
        (
            "~/.config/starship.toml",
            paths.home.join(".config/starship.toml").exists(),
        ),
        ("~/.tmux.conf", paths.home.join(".tmux.conf").exists()),
        ("~/.config/nvim", paths.home.join(".config/nvim").exists()),
        (
            "~/.config/workmux/config.yaml",
            paths.home.join(".config/workmux/config.yaml").exists(),
        ),
    ];
    for (label, present) in checks {
        check(
            &style,
            label,
            present,
            if present { "present" } else { "missing" },
        );
    }
    ui::say("");

    if missing.is_empty() {
        ui::ok(&style, "All enabled applications are present");
    } else {
        ui::warn(
            &style,
            &format!("Missing enabled apps: {}", missing.join(", ")),
        );
        ui::say("  Run: dotbat install");
    }
    ui::say("");

    let _ = state;
    Ok(missing.is_empty())
}

fn has_shell_block(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    (text.contains(crate::backup::START_MARKER) && text.contains(crate::backup::END_MARKER))
        || (text.contains(crate::backup::DOTBAT_START_MARKER)
            && text.contains(crate::backup::DOTBAT_END_MARKER))
}

fn macos_version() -> String {
    if cfg!(target_os = "macos") {
        let version = brew::command_output("sw_vers", &["-productVersion"]);
        if !version.is_empty() {
            return version;
        }
    }
    std::env::consts::OS.to_string()
}

fn row(style: &Style, label: &str, value: &str) {
    ui::say(&format!("  {:<14} {value}", style.muted(label)));
}

fn check(style: &Style, label: &str, present: bool, detail: &str) {
    let mark = if present {
        style.ok("✓")
    } else {
        style.fail("×")
    };
    ui::say(&format!("  {mark} {label:<16} {}", style.muted(detail)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_detection_accepts_both_markers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("zshrc");
        fs::write(
            &path,
            format!(
                "{}\nx\n{}\n",
                crate::backup::START_MARKER,
                crate::backup::END_MARKER
            ),
        )
        .unwrap();
        assert!(has_shell_block(&path));
        fs::write(
            &path,
            format!(
                "{}\nx\n{}\n",
                crate::backup::DOTBAT_START_MARKER,
                crate::backup::DOTBAT_END_MARKER
            ),
        )
        .unwrap();
        assert!(has_shell_block(&path));
        fs::write(&path, "nothing").unwrap();
        assert!(!has_shell_block(&path));
    }

    #[test]
    fn paths_are_resolvable() {
        let paths = Paths::resolve();
        assert!(paths.home.is_absolute());
    }
}
