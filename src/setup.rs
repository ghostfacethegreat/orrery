//! Interactive first-run setup wizard.
//!
//! The wizard only runs on a real terminal. Piped or CI invocations exit
//! immediately instead of blocking on a prompt.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::config::{Config, LoadOptions, AGENTS, THEMES};
use crate::install::{self, InstallOptions};
use crate::paths::Paths;
use crate::state;
use crate::ui::{self, Style};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub tier: String,
    pub theme: String,
    pub nvim_profile: String,
    pub agent: String,
    pub visual: String,
    pub work: String,
    pub school: String,
    pub personal: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            tier: "standard".to_string(),
            theme: "bat-midnight".to_string(),
            nvim_profile: "dotbat".to_string(),
            agent: "opencode".to_string(),
            visual: "cursor".to_string(),
            work: "~/Work".to_string(),
            school: "~/School".to_string(),
            personal: "~/Personal".to_string(),
        }
    }
}

pub fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let style = Style::detect();
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        ui::warn(&style, "dotbat setup needs an interactive terminal.");
        ui::info(&style, "Non-interactive alternatives:");
        ui::info(
            &style,
            "  dotbat install --minimal|--standard|--full [--dry-run]",
        );
        ui::info(&style, "  edit ~/.config/dotbat/dotbat.toml directly");
        return Ok(1);
    }

    ui::say("");
    ui::say(&format!(
        "  {} {}",
        style.heading(".Bat setup"),
        style.muted(crate::VERSION)
    ));
    ui::say("  Answer a few questions; nothing changes until you confirm.");
    ui::say("");

    let paths = Paths::resolve();
    let mut prefs = Preferences::default();

    let tier = choose(&style, "Profile", &["Minimal", "Standard", "Full"], 1)?;
    prefs.tier = ["minimal", "standard", "full"][tier].to_string();

    let theme = choose(&style, "Theme", &["Midnight", "Ultraviolet", "Ice"], 0)?;
    prefs.theme = THEMES[theme].to_string();

    let nvim = choose(
        &style,
        "Neovim profile",
        &["Built-in .Bat config", "LazyVim starter"],
        0,
    )?;
    prefs.nvim_profile = ["dotbat", "lazyvim"][nvim].to_string();

    let agent_labels: Vec<&str> = AGENTS.to_vec();
    let default_agent = agent_labels
        .iter()
        .position(|agent| *agent == "opencode")
        .unwrap_or(0);
    let agent = choose(&style, "Coding agent", &agent_labels, default_agent)?;
    prefs.agent = AGENTS[agent].to_string();

    prefs.work = ask(&style, "Work projects directory", &prefs.work)?;
    prefs.school = ask(&style, "School projects directory", &prefs.school)?;
    prefs.personal = ask(&style, "Personal projects directory", &prefs.personal)?;

    ui::say("");
    ui::step(&style, "Review");
    ui::rule(&style, 66);
    ui::say(&format!("  Profile:    {}", prefs.tier));
    ui::say(&format!("  Theme:      {}", prefs.theme));
    ui::say(&format!("  Neovim:     {}", prefs.nvim_profile));
    ui::say(&format!("  Agent:      {}", prefs.agent));
    ui::say(&format!("  Work:       {}", prefs.work));
    ui::say(&format!("  School:     {}", prefs.school));
    ui::say(&format!("  Personal:   {}", prefs.personal));
    ui::say("");

    let config = Config::load(LoadOptions {
        root: Some(paths.repo.clone()),
        profile: Some(prefs.tier.clone()),
        user_path: Some(paths.user_config()),
    })?;
    ui::step(&style, "Applications for this profile");
    let enabled = config.enabled_apps();
    for app in &enabled {
        ui::say(&format!(
            "  · {:<20} {}",
            app.name,
            style.muted(&app.category)
        ));
    }
    ui::info(&style, &format!("{} applications selected", enabled.len()));
    ui::say("");

    if !ui::prompt_yes(&style, "Save these preferences and install now?", false) {
        ui::warn(&style, "Cancelled; no changes were made.");
        return Ok(0);
    }

    let user_config = paths.user_config();
    let existing = read_existing(&user_config)?;
    let merged = merge_preferences(&existing, &prefs);
    if let Some(parent) = user_config.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(&merged)?;
    state::write_atomic(&user_config, &text)?;
    ui::ok(&style, &format!("Saved {}", user_config.display()));

    install::install(InstallOptions {
        tier: Some(prefs.tier.clone()),
        dry_run: false,
        install_homebrew: false,
        yes: true,
        root: None,
    })?;
    Ok(0)
}

fn read_existing(path: &Path) -> Result<toml::Value, Box<dyn std::error::Error>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Ok(toml::Value::Table(Default::default()))
        }
        Err(error) => Err(error.into()),
    }
}

/// Merge only the settings the wizard owns into an existing document.
pub fn merge_preferences(existing: &toml::Value, prefs: &Preferences) -> toml::Value {
    let mut root = existing.as_table().cloned().unwrap_or_default();

    let profile = root
        .entry("profile".to_string())
        .or_insert_with(|| toml::Value::Table(Default::default()));
    if let Some(table) = profile.as_table_mut() {
        table.insert("tier".to_string(), toml::Value::String(prefs.tier.clone()));
    }

    let appearance = root
        .entry("appearance".to_string())
        .or_insert_with(|| toml::Value::Table(Default::default()));
    if let Some(table) = appearance.as_table_mut() {
        table.insert(
            "theme".to_string(),
            toml::Value::String(prefs.theme.clone()),
        );
    }

    let editor = root
        .entry("editor".to_string())
        .or_insert_with(|| toml::Value::Table(Default::default()));
    if let Some(table) = editor.as_table_mut() {
        table.insert(
            "nvim_profile".to_string(),
            toml::Value::String(prefs.nvim_profile.clone()),
        );
        table.insert(
            "agent".to_string(),
            toml::Value::String(prefs.agent.clone()),
        );
        table.insert(
            "visual".to_string(),
            toml::Value::String(prefs.visual.clone()),
        );
    }

    let workspaces = root
        .entry("workspaces".to_string())
        .or_insert_with(|| toml::Value::Table(Default::default()));
    if let Some(table) = workspaces.as_table_mut() {
        table.insert("work".to_string(), toml::Value::String(prefs.work.clone()));
        table.insert(
            "school".to_string(),
            toml::Value::String(prefs.school.clone()),
        );
        table.insert(
            "personal".to_string(),
            toml::Value::String(prefs.personal.clone()),
        );
    }

    let paths = root
        .entry("paths".to_string())
        .or_insert_with(|| toml::Value::Table(Default::default()));
    if let Some(table) = paths.as_table_mut() {
        let mut projects = Vec::new();
        for value in [&prefs.work, &prefs.school, &prefs.personal] {
            if !projects.contains(value) {
                projects.push(value.clone());
            }
        }
        table.insert(
            "projects".to_string(),
            toml::Value::Array(projects.into_iter().map(toml::Value::String).collect()),
        );
    }

    toml::Value::Table(root)
}

fn choose(
    style: &Style,
    label: &str,
    options: &[&str],
    default: usize,
) -> Result<usize, Box<dyn std::error::Error>> {
    ui::say(&style.heading(label));
    for (index, option) in options.iter().enumerate() {
        let marker = if index == default { "*" } else { " " };
        ui::say(&format!("  {marker} {}. {option}", index + 1));
    }
    loop {
        let answer = ask_raw(&format!("Choose 1-{} [{}]: ", options.len(), default + 1))?;
        if answer.is_empty() {
            return Ok(default);
        }
        if answer == "q" {
            return Err("cancelled".into());
        }
        if let Ok(value) = answer.parse::<usize>() {
            if value >= 1 && value <= options.len() {
                return Ok(value - 1);
            }
        }
        ui::warn(style, "Enter a number from the list, or q to cancel.");
    }
}

fn ask(style: &Style, label: &str, default: &str) -> Result<String, Box<dyn std::error::Error>> {
    let answer = ask_raw(&format!("{} [{}]: ", style.heading(label), default))?;
    if answer.is_empty() {
        Ok(default.to_string())
    } else if answer == "q" {
        Err("cancelled".into())
    } else {
        Ok(answer)
    }
}

fn ask_raw(prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line)?;
    if read == 0 {
        return Err("cancelled".into());
    }
    Ok(line.trim().to_string())
}

#[allow(dead_code)]
fn expand(value: &str) -> PathBuf {
    crate::paths::expand(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_preserves_unrelated_settings() {
        let existing: toml::Value = toml::from_str(
            "[profile]\ntier = \"standard\"\nname = \"Mine\"\n[install]\nshell_block = false\n[custom]\nkeep = true\n",
        )
        .unwrap();
        let prefs = Preferences {
            tier: "minimal".to_string(),
            theme: "bat-ice".to_string(),
            ..Preferences::default()
        };
        let merged = merge_preferences(&existing, &prefs);
        assert_eq!(merged["profile"]["tier"].as_str(), Some("minimal"));
        assert_eq!(merged["profile"]["name"].as_str(), Some("Mine"));
        assert_eq!(merged["install"]["shell_block"].as_bool(), Some(false));
        assert_eq!(merged["custom"]["keep"].as_bool(), Some(true));
        assert_eq!(merged["appearance"]["theme"].as_str(), Some("bat-ice"));
        assert_eq!(merged["paths"]["projects"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn merge_deduplicates_workspace_paths() {
        let prefs = Preferences {
            work: "~/Projects".to_string(),
            school: "~/Projects".to_string(),
            personal: "~/Personal".to_string(),
            ..Preferences::default()
        };
        let merged = merge_preferences(&toml::Value::Table(Default::default()), &prefs);
        assert_eq!(merged["paths"]["projects"].as_array().unwrap().len(), 2);
    }
}
