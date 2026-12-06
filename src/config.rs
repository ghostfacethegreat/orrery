//! Layered configuration: defaults, profile, user overrides, validation.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::catalog::{self, App};
use crate::paths::{self, Paths};

pub const SCHEMA_VERSION: i64 = 1;
pub const TIERS: &[&str] = &["minimal", "standard", "full"];
pub const THEMES: &[&str] = &["bat-midnight", "bat-ultraviolet", "bat-ice"];
pub const NVIM_PROFILES: &[&str] = &["dotbat", "orrery", "lazyvim"];
pub const AGENTS: &[&str] = &[
    "opencode", "pi", "codex", "claude", "gemini", "hermes", "cursor",
];
pub const DEVELOPMENT_KEYS: &[&str] = &["python", "node", "lua", "luau", "pytorch"];

#[derive(Debug, Clone)]
pub struct ConfigError {
    pub errors: Vec<String>,
}

impl ConfigError {
    pub fn new(errors: Vec<String>) -> Self {
        Self { errors }
    }

    pub fn single(message: impl Into<String>) -> Self {
        Self {
            errors: vec![message.into()],
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.errors.join("\n"))
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Clone)]
pub struct Selection {
    pub app: App,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub data: toml::Value,
    pub apps: Vec<App>,
    pub selections: Vec<Selection>,
    pub sources: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    pub root: Option<PathBuf>,
    pub profile: Option<String>,
    pub user_path: Option<PathBuf>,
}

impl Config {
    pub fn load(options: LoadOptions) -> Result<Self, ConfigError> {
        let root = options.root.unwrap_or_else(paths::repo_root);
        let mut sources = Vec::new();

        let base_path = defaults_path(&root);
        let catalog_path = catalog_path(&root);
        if !base_path.is_file() {
            return Err(ConfigError::single(format!(
                "Missing default configuration: {}",
                base_path.display()
            )));
        }
        if !catalog_path.is_file() {
            return Err(ConfigError::single(format!(
                "Missing application catalog: {}",
                catalog_path.display()
            )));
        }

        let mut data = load_file(&base_path)?;
        sources.push(base_path);

        let base_tier = data
            .get("profile")
            .and_then(|profile| profile.get("tier"))
            .and_then(toml::Value::as_str)
            .unwrap_or("standard")
            .to_string();
        let mut requested_profile = options.profile.unwrap_or_else(|| base_tier.clone());
        if !TIERS.contains(&requested_profile.as_str()) {
            requested_profile = base_tier;
        }
        let profile_file = profile_path(&requested_profile, &root);
        let mut profile_data: Option<toml::Value> = None;
        if profile_file.is_file() {
            profile_data = Some(load_file(&profile_file)?);
            sources.push(profile_file);
        }

        let override_path = options
            .user_path
            .unwrap_or_else(|| Paths::resolve().user_config());

        if let Some(profile_data) = profile_data {
            let mut tier_overlay = toml::map::Map::new();
            tier_overlay.insert(
                "tier".to_string(),
                toml::Value::String(requested_profile.clone()),
            );
            let mut profile_table = toml::map::Map::new();
            profile_table.insert("profile".to_string(), toml::Value::Table(tier_overlay));
            data = deep_merge(&data, &toml::Value::Table(profile_table));
            if let Some(applications) = profile_data.get("applications") {
                let mut overlay = toml::map::Map::new();
                overlay.insert("applications".to_string(), applications.clone());
                data = deep_merge(&data, &toml::Value::Table(overlay));
            }
            if let Some(development) = profile_data.get("development") {
                let mut overlay = toml::map::Map::new();
                overlay.insert("development".to_string(), development.clone());
                data = deep_merge(&data, &toml::Value::Table(overlay));
            }
        }

        if override_path.is_file() {
            let override_data = load_file(&override_path)?;
            data = deep_merge(&data, &override_data);
            sources.push(override_path);
        }

        let mut errors = Vec::new();
        validate_shape(&data, &mut errors);
        let apps = catalog::load_catalog(&catalog_path, &mut errors);
        if !errors.is_empty() {
            return Err(ConfigError::new(errors));
        }
        let selections = resolve(&data, &apps)?;
        Ok(Self {
            data,
            apps,
            selections,
            sources,
        })
    }

    pub fn profile_name(&self) -> String {
        self.data
            .get("profile")
            .and_then(|profile| profile.get("name"))
            .and_then(toml::Value::as_str)
            .unwrap_or(".Bat")
            .to_string()
    }

    pub fn tier(&self) -> String {
        self.data
            .get("profile")
            .and_then(|profile| profile.get("tier"))
            .and_then(toml::Value::as_str)
            .unwrap_or("standard")
            .to_string()
    }

    pub fn theme(&self) -> String {
        self.data
            .get("appearance")
            .and_then(|appearance| appearance.get("theme"))
            .and_then(toml::Value::as_str)
            .unwrap_or("bat-midnight")
            .to_string()
    }

    pub fn welcome(&self) -> bool {
        self.data
            .get("appearance")
            .and_then(|appearance| appearance.get("welcome"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true)
    }

    /// Startup banner on/off. Falls back to `welcome` when unset so older
    /// configs that disabled the greeting stay quiet.
    pub fn banner_enabled(&self) -> bool {
        self.data
            .get("appearance")
            .and_then(|appearance| appearance.get("banner"))
            .and_then(toml::Value::as_bool)
            .unwrap_or_else(|| self.welcome())
    }

    pub fn system_info_enabled(&self) -> bool {
        self.data
            .get("appearance")
            .and_then(|appearance| appearance.get("system_info"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true)
    }

    pub fn banner_color(&self) -> String {
        self.data
            .get("appearance")
            .and_then(|appearance| appearance.get("banner_color"))
            .and_then(toml::Value::as_str)
            .unwrap_or("auto")
            .to_string()
    }

    /// Fixed artwork seed; 0 means "random each session".
    pub fn banner_seed(&self) -> u64 {
        self.data
            .get("appearance")
            .and_then(|appearance| appearance.get("banner_seed"))
            .and_then(toml::Value::as_integer)
            .unwrap_or(0)
            .max(0) as u64
    }

    pub fn nvim_profile(&self) -> String {
        self.data
            .get("editor")
            .and_then(|editor| editor.get("nvim_profile"))
            .and_then(toml::Value::as_str)
            .unwrap_or("dotbat")
            .to_string()
    }

    pub fn agent(&self) -> String {
        self.data
            .get("editor")
            .and_then(|editor| editor.get("agent"))
            .and_then(toml::Value::as_str)
            .unwrap_or("opencode")
            .to_string()
    }

    pub fn visual_editor(&self) -> String {
        self.data
            .get("editor")
            .and_then(|editor| editor.get("visual"))
            .and_then(toml::Value::as_str)
            .unwrap_or("cursor")
            .to_string()
    }

    pub fn projects(&self) -> Vec<PathBuf> {
        self.data
            .get("paths")
            .and_then(|paths| paths.get("projects"))
            .and_then(toml::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .map(paths::expand)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn enabled_apps(&self) -> Vec<&App> {
        self.selections
            .iter()
            .filter(|selection| selection.enabled)
            .map(|selection| &selection.app)
            .collect()
    }

    pub fn app(&self, name: &str) -> Option<&App> {
        self.apps
            .iter()
            .find(|app| app.name == name || app.synonyms.iter().any(|synonym| synonym == name))
    }

    pub fn enabled(&self, name: &str) -> bool {
        let Some(app) = self.app(name) else {
            return false;
        };
        self.selections
            .iter()
            .find(|selection| selection.app.name == app.name)
            .map(|selection| selection.enabled)
            .unwrap_or(false)
    }

    pub fn install_flag(&self, key: &str, default: bool) -> bool {
        self.data
            .get("install")
            .and_then(|install| install.get(key))
            .and_then(toml::Value::as_bool)
            .unwrap_or(default)
    }

    pub fn to_json(&self) -> serde_json::Value {
        let mut applications = serde_json::Map::new();
        for selection in &self.selections {
            applications.insert(
                selection.app.name.clone(),
                serde_json::Value::Bool(selection.enabled),
            );
        }
        let mut profile = serde_json::Map::new();
        profile.insert("name".to_string(), self.profile_name().into());
        profile.insert("tier".to_string(), self.tier().into());
        profile.insert(
            "architecture".to_string(),
            self.data
                .get("profile")
                .and_then(|profile| profile.get("architecture"))
                .and_then(toml::Value::as_str)
                .unwrap_or("arm64")
                .into(),
        );
        profile.insert(
            "shell".to_string(),
            self.data
                .get("profile")
                .and_then(|profile| profile.get("shell"))
                .and_then(toml::Value::as_str)
                .unwrap_or("zsh")
                .into(),
        );
        let mut editor = serde_json::Map::new();
        editor.insert("nvim_profile".to_string(), self.nvim_profile().into());
        editor.insert("agent".to_string(), self.agent().into());
        editor.insert("visual".to_string(), self.visual_editor().into());
        let mut root = serde_json::Map::new();
        root.insert("profile".to_string(), profile.into());
        root.insert("theme".to_string(), self.theme().into());
        root.insert("editor".to_string(), editor.into());
        root.insert(
            "projects".to_string(),
            self.projects()
                .iter()
                .map(|path| serde_json::Value::String(path.display().to_string()))
                .collect::<Vec<_>>()
                .into(),
        );
        root.insert("applications".to_string(), applications.into());
        root.insert(
            "sources".to_string(),
            self.sources
                .iter()
                .map(|path| serde_json::Value::String(path.display().to_string()))
                .collect::<Vec<_>>()
                .into(),
        );
        serde_json::Value::Object(root)
    }
}

pub fn catalog_path(root: &Path) -> PathBuf {
    root.join("config/applications.toml")
}

pub fn defaults_path(root: &Path) -> PathBuf {
    let modern = root.join("config/dotbat.toml");
    if modern.is_file() {
        modern
    } else {
        // Legacy checkouts shipped `config/orrery.toml`.
        root.join("config/orrery.toml")
    }
}

pub fn profile_path(name: &str, root: &Path) -> PathBuf {
    root.join("config/profiles").join(format!("{name}.toml"))
}

fn load_file(path: &Path) -> Result<toml::Value, ConfigError> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| ConfigError::single(format!("{}: {error}", path.display())))?;
    toml::from_str(&text)
        .map_err(|error| ConfigError::single(format!("{}: {error}", path.display())))
}

/// Set one string key inside one `[section]` in a TOML document, preserving
/// comments and unrelated lines. Missing sections/keys are appended.
/// The value is written as a quoted TOML string.
/// Section name from a TOML header line, tolerating leading whitespace and
/// trailing comments: `[appearance] # mine` -> `appearance`.
fn toml_header_name(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix('[')?;
    let end = rest.find(']')?;
    Some(rest[..end].trim().to_string())
}

/// Trailing comment of a `key = value # comment` line (the `#` must sit
/// outside any quoted string), returned with its preceding whitespace.
fn toml_trailing_comment(line: &str) -> String {
    let mut in_str = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_str => escaped = true,
            '"' => in_str = !in_str,
            '#' if !in_str => {
                return format!(" {}", line[index..].trim_end());
            }
            _ => {}
        }
    }
    String::new()
}

pub fn set_toml_string(text: &str, section: &str, key: &str, value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    let replacement = format!("{key} = \"{escaped}\"");
    let header = format!("[{section}]");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut current_section: Option<String> = None;
    let mut section_end: Option<usize> = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if let Some(name) = toml_header_name(line) {
            if current_section.as_deref() == Some(section) && section_end.is_none() {
                section_end = Some(index);
            }
            current_section = Some(name);
            continue;
        }
        if current_section.as_deref() == Some(section) {
            let mut parts = line.splitn(2, '=');
            if let Some(first) = parts.next() {
                if first.trim() == key && !trimmed.starts_with('#') {
                    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                    let comment = toml_trailing_comment(line);
                    lines[index] = format!("{indent}{replacement}{comment}");
                    return lines.join("\n") + "\n";
                }
            }
        }
    }
    if current_section.as_deref() == Some(section) {
        section_end = Some(lines.len());
    }
    match section_end {
        Some(at) => lines.insert(at, replacement),
        None => {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(header);
            lines.push(replacement);
        }
    }
    lines.join("\n") + "\n"
}

/// Persist one user setting (`[section] key = "value"`) and verify the
/// resolved configuration still loads. On any failure the original file
/// (or its absence) is restored and the error is returned; a setting is
/// never reported as applied when it was not.
pub fn set_user_setting(
    user_path: &Path,
    root: &Path,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), ConfigError> {
    let original = std::fs::read_to_string(user_path).ok();
    let text = original.clone().unwrap_or_default();
    let updated = set_toml_string(&text, section, key, value);
    if original.as_deref() == Some(updated.as_str()) {
        return Ok(());
    }
    if let Some(parent) = user_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| ConfigError::single(format!("{}: {error}", user_path.display())))?;
    }
    crate::state::write_atomic(user_path, &updated)
        .map_err(|error| ConfigError::single(format!("{}: {error}", user_path.display())))?;
    let verify = Config::load(LoadOptions {
        root: Some(root.to_path_buf()),
        profile: None,
        user_path: Some(user_path.to_path_buf()),
    });
    if let Err(error) = verify {
        match &original {
            Some(text) => {
                let _ = crate::state::write_atomic(user_path, text);
            }
            None => {
                let _ = std::fs::remove_file(user_path);
            }
        }
        return Err(error);
    }
    Ok(())
}

pub fn deep_merge(base: &toml::Value, overlay: &toml::Value) -> toml::Value {
    match (base, overlay) {
        (toml::Value::Table(base_table), toml::Value::Table(overlay_table)) => {
            let mut result = base_table.clone();
            for (key, value) in overlay_table {
                let merged = match result.get(key) {
                    Some(existing) => deep_merge(existing, value),
                    None => value.clone(),
                };
                result.insert(key.clone(), merged);
            }
            toml::Value::Table(result)
        }
        (_, value) => value.clone(),
    }
}

fn validate_shape(data: &toml::Value, errors: &mut Vec<String>) {
    if data.get("schema_version").and_then(toml::Value::as_integer) != Some(SCHEMA_VERSION) {
        errors.push(format!("schema_version must be {SCHEMA_VERSION}"));
    }

    let empty_profile = toml::map::Map::new();
    let profile_table = match data.get("profile").and_then(toml::Value::as_table) {
        Some(table) => table,
        _ => {
            errors.push("[profile] must be a table".to_string());
            &empty_profile
        }
    };
    for key in ["name", "tier", "architecture", "shell"] {
        if let Some(value) = profile_table.get(key) {
            if !value.is_str() {
                errors.push(format!("profile.{key} must be a string"));
            }
        }
    }
    let tier = profile_table
        .get("tier")
        .and_then(toml::Value::as_str)
        .unwrap_or("standard");
    if !TIERS.contains(&tier) {
        errors.push(format!("profile.tier must be one of: {}", TIERS.join(", ")));
    }
    let architecture = profile_table
        .get("architecture")
        .and_then(toml::Value::as_str)
        .unwrap_or("arm64");
    if !["arm64", "x86_64"].contains(&architecture) {
        errors.push("profile.architecture must be arm64 or x86_64".to_string());
    }
    let shell = profile_table
        .get("shell")
        .and_then(toml::Value::as_str)
        .unwrap_or("zsh");
    if shell != "zsh" {
        errors.push("profile.shell must be zsh (.Bat does not manage other shells)".to_string());
    }

    if let Some(applications) = data.get("applications") {
        match applications.as_table() {
            Some(table) => {
                for (name, value) in table {
                    if !value.is_bool() {
                        errors.push(format!("applications.{name} must be true or false"));
                    }
                }
            }
            None => errors.push("[applications] must be a table".to_string()),
        }
    }

    if let Some(development) = data.get("development") {
        match development.as_table() {
            Some(table) => {
                for (name, value) in table {
                    if !DEVELOPMENT_KEYS.contains(&name.as_str()) {
                        errors.push(format!(
                            "development.{name} is not a known option ({})",
                            DEVELOPMENT_KEYS.join(", ")
                        ));
                    } else if !value.is_bool() {
                        errors.push(format!("development.{name} must be true or false"));
                    }
                }
            }
            None => errors.push("[development] must be a table".to_string()),
        }
    }

    if let Some(appearance) = data.get("appearance") {
        match appearance.as_table() {
            Some(table) => {
                let theme = table
                    .get("theme")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("bat-midnight");
                if !THEMES.contains(&theme) {
                    errors.push(format!(
                        "appearance.theme must be one of: {}",
                        THEMES.join(", ")
                    ));
                }
                for key in ["welcome", "nerd_fonts", "banner", "system_info"] {
                    if let Some(value) = table.get(key) {
                        if !value.is_bool() {
                            errors.push(format!("appearance.{key} must be true or false"));
                        }
                    }
                }
                if let Some(value) = table.get("banner_color") {
                    match value.as_str() {
                        Some("auto" | "truecolor" | "256" | "ansi" | "mono") => {}
                        _ => errors.push(
                            "appearance.banner_color must be one of: auto, truecolor, 256, ansi, mono"
                                .to_string(),
                        ),
                    }
                }
                if let Some(value) = table.get("banner_seed") {
                    match value.as_integer() {
                        Some(seed) if seed >= 0 => {}
                        _ => errors.push(
                            "appearance.banner_seed must be a non-negative integer (0 chooses randomly)"
                                .to_string(),
                        ),
                    }
                }
            }
            None => errors.push("[appearance] must be a table".to_string()),
        }
    }

    if let Some(paths_value) = data.get("paths") {
        match paths_value.as_table() {
            Some(table) => match table.get("projects") {
                None => {}
                Some(value) => match value.as_array() {
                    Some(items) if items.iter().all(toml::Value::is_str) => {}
                    _ => errors
                        .push("paths.projects must be an array of directory paths".to_string()),
                },
            },
            None => errors.push("[paths] must be a table".to_string()),
        }
    }

    if let Some(editor) = data.get("editor") {
        match editor.as_table() {
            Some(table) => {
                let nvim = table
                    .get("nvim_profile")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("dotbat");
                if !NVIM_PROFILES.contains(&nvim) {
                    errors.push(format!(
                        "editor.nvim_profile must be one of: {}",
                        NVIM_PROFILES.join(", ")
                    ));
                }
                let agent = table
                    .get("agent")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("opencode");
                if !AGENTS.contains(&agent) {
                    errors.push(format!(
                        "editor.agent must be one of: {}",
                        AGENTS.join(", ")
                    ));
                }
                if let Some(value) = table.get("visual") {
                    if !value.is_str() {
                        errors.push("editor.visual must be a string".to_string());
                    }
                }
            }
            None => errors.push("[editor] must be a table".to_string()),
        }
    }

    if let Some(install) = data.get("install") {
        match install.as_table() {
            Some(table) => {
                for key in ["tmux_plugins", "shell_block"] {
                    if let Some(value) = table.get(key) {
                        if !value.is_bool() {
                            errors.push(format!("install.{key} must be true or false"));
                        }
                    }
                }
                if let Some(retention) = table.get("backup_retention_days") {
                    match retention.as_integer() {
                        Some(value) if value >= 0 => {}
                        _ => errors.push(
                            "install.backup_retention_days must be a non-negative integer"
                                .to_string(),
                        ),
                    }
                }
            }
            None => errors.push("[install] must be a table".to_string()),
        }
    }
}

fn resolve(data: &toml::Value, apps: &[App]) -> Result<Vec<Selection>, ConfigError> {
    let tier = data
        .get("profile")
        .and_then(|profile| profile.get("tier"))
        .and_then(toml::Value::as_str)
        .unwrap_or("standard");
    let chain: &[&str] = match tier {
        "minimal" => &["minimal"],
        "full" => &["minimal", "standard", "full"],
        _ => &["minimal", "standard"],
    };
    let overrides = data
        .get("applications")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    let development = data
        .get("development")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    let dev_map = [
        ("python", "python"),
        ("node", "node"),
        ("lua", "lua"),
        ("luau", "luau"),
    ];

    let mut known: HashSet<&str> = apps.iter().map(|app| app.name.as_str()).collect();
    for app in apps {
        for synonym in &app.synonyms {
            known.insert(synonym);
        }
    }
    for name in overrides.keys() {
        if !known.contains(name.as_str()) {
            return Err(ConfigError::single(format!(
                "applications.{name} is not in the catalog. Run 'dotbat apps --all' to list names."
            )));
        }
    }
    for (key, name) in dev_map {
        if development.contains_key(key) && !known.contains(name) {
            return Err(ConfigError::single(format!(
                "development.{key} has no matching catalog application"
            )));
        }
    }

    let mut resolved: BTreeMap<String, bool> = BTreeMap::new();
    for app in apps {
        resolved.insert(
            app.name.clone(),
            app.tiers.iter().any(|item| chain.contains(&item.as_str())),
        );
    }
    for (key, name) in dev_map {
        if let Some(value) = development.get(key).and_then(toml::Value::as_bool) {
            resolved.insert(name.to_string(), value);
        }
    }
    for (name, value) in &overrides {
        if let Some(app) = apps
            .iter()
            .find(|app| app.name == *name || app.synonyms.contains(name))
        {
            resolved.insert(app.name.clone(), value.as_bool().unwrap_or(false));
        }
    }

    Ok(apps
        .iter()
        .map(|app| Selection {
            app: app.clone(),
            enabled: resolved.get(&app.name).copied().unwrap_or(false),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        paths::repo_root()
    }

    fn load(profile: Option<&str>, user_path: Option<PathBuf>) -> Config {
        Config::load(LoadOptions {
            root: Some(root()),
            profile: profile.map(str::to_string),
            user_path: Some(user_path.unwrap_or_else(|| PathBuf::from("/nonexistent/none.toml"))),
        })
        .unwrap()
    }

    #[test]
    fn defaults_are_valid() {
        let config = load(None, None);
        assert_eq!(config.tier(), "standard");
        assert_eq!(config.theme(), "bat-midnight");
        assert!(config.enabled("starship"));
        assert!(config.enabled("rustup"));
        assert!(!config.enabled("herdr"));
        assert!(config.apps.len() > 20);
    }

    #[test]
    fn tiers_are_cumulative() {
        let minimal = load(Some("minimal"), None);
        let full = load(Some("full"), None);
        assert!(!minimal.enabled("atuin"));
        assert!(full.enabled("atuin"));
        assert!(full.enabled("herdr"));
        assert!(full.enabled("nushell"));
    }

    #[test]
    fn user_override_wins() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("override.toml");
        std::fs::write(
            &path,
            "[applications]\nherdr = true\n[editor]\nnvim_profile = \"lazyvim\"\nagent = \"hermes\"\n",
        )
        .unwrap();
        let config = load(None, Some(path));
        assert!(config.enabled("herdr"));
        assert_eq!(config.nvim_profile(), "lazyvim");
        assert_eq!(config.agent(), "hermes");
    }

    #[test]
    fn invalid_values_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.toml");
        std::fs::write(&path, "[applications]\nnot_an_app = true\n").unwrap();
        assert!(Config::load(LoadOptions {
            root: Some(root()),
            profile: None,
            user_path: Some(path),
        })
        .is_err());
    }

    #[test]
    fn deep_merge_nested_tables() {
        let base: toml::Value = toml::from_str("[a]\nx = 1\ny = 2\n").unwrap();
        let overlay: toml::Value = toml::from_str("[a]\ny = 3\n").unwrap();
        let merged = deep_merge(&base, &overlay);
        assert_eq!(merged["a"]["x"].as_integer(), Some(1));
        assert_eq!(merged["a"]["y"].as_integer(), Some(3));
    }

    #[test]
    fn set_toml_string_preserves_comments_and_adds_keys() {
        let text = "# keep me\n[profile]\ntier = \"standard\" # trailing\n\n[appearance]\nwelcome = true\n";
        let updated = set_toml_string(text, "appearance", "theme", "bat-ice");
        assert!(updated.contains("# keep me"));
        assert!(updated.contains("theme = \"bat-ice\""));
        assert!(updated.contains("tier = \"standard\" # trailing"));
        let replaced = set_toml_string(&updated, "appearance", "theme", "bat-ultraviolet");
        assert!(replaced.contains("theme = \"bat-ultraviolet\""));
        assert!(!replaced.contains("bat-ice"));
        let new_section = set_toml_string(&replaced, "editor", "agent", "pi");
        assert!(new_section.contains("[editor]\nagent = \"pi\""));
        let parsed: toml::Value = toml::from_str(&new_section).unwrap();
        assert_eq!(parsed["editor"]["agent"].as_str(), Some("pi"));
    }

    #[test]
    fn set_toml_string_handles_commented_headers_and_keeps_line_comments() {
        let text = "[appearance] # my theme choices\ntheme = \"bat-midnight\" # picked in June\nwelcome = true\n";
        let updated = set_toml_string(text, "appearance", "theme", "bat-ice");
        // No duplicate [appearance] section is created…
        assert_eq!(updated.matches("[appearance]").count(), 1, "{updated}");
        // …the key is replaced in place, keeping its trailing comment.
        assert!(
            updated.contains("theme = \"bat-ice\" # picked in June"),
            "{updated}"
        );
        assert!(updated.contains("# my theme choices"), "{updated}");
        let parsed: toml::Value = toml::from_str(&updated).unwrap();
        assert_eq!(parsed["appearance"]["theme"].as_str(), Some("bat-ice"));
        // A new key lands inside the existing (commented) section.
        let extended = set_toml_string(&updated, "appearance", "banner", "true");
        let parsed: toml::Value = toml::from_str(&extended).unwrap();
        assert_eq!(parsed["appearance"]["banner"].as_str(), Some("true"));
        assert_eq!(extended.matches("[appearance]").count(), 1, "{extended}");
    }

    #[test]
    fn set_user_setting_persists_and_rolls_back_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("user.toml");
        set_user_setting(&path, &root(), "appearance", "theme", "bat-ice").unwrap();
        let config = load(None, Some(path.clone()));
        assert_eq!(config.theme(), "bat-ice");
        // A value validation rejects must not be left behind.
        let before = std::fs::read_to_string(&path).unwrap();
        assert!(set_user_setting(&path, &root(), "appearance", "theme", "no-such-theme").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    }
}
