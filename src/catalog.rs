//! Application catalog model and TOML parsing.

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::paths;

pub const APP_KINDS: &[&str] = &["formula", "cask", "npm", "manual"];
pub const TIERS: &[&str] = &["minimal", "standard", "full"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub app_path: String,
    #[serde(default)]
    pub detect_paths: Vec<String>,
    #[serde(default)]
    pub tiers: Vec<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub ignore_scripts: bool,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub synonyms: Vec<String>,
}

impl App {
    pub fn install_command(&self) -> String {
        match self.kind.as_str() {
            "formula" => format!("brew install {}", self.package),
            "cask" => format!("brew install --cask {}", self.package),
            "npm" => {
                let flags = if self.ignore_scripts {
                    " --ignore-scripts"
                } else {
                    ""
                };
                format!("npm install -g{flags} {}", self.package)
            }
            _ => "Manual installation".to_string(),
        }
    }

    pub fn detect_paths(&self) -> Vec<String> {
        let mut result = Vec::new();
        for candidate in std::iter::once(&self.app_path).chain(self.detect_paths.iter()) {
            if candidate.is_empty() {
                continue;
            }
            let expanded = paths::expand(candidate).display().to_string();
            if !result.contains(&expanded) {
                result.push(expanded);
            }
            if !Path::new(candidate).is_absolute() {
                if let Ok(absolute) = std::path::absolute(candidate) {
                    let absolute = absolute.display().to_string();
                    if !result.contains(&absolute) {
                        result.push(absolute);
                    }
                }
            }
        }
        if self.app_path.ends_with(".app") {
            if let Some(name) = Path::new(&self.app_path).file_name() {
                let name = name.to_string_lossy();
                for base in [
                    "/Applications",
                    &format!("{}/Applications", paths::home_dir().display()),
                ] {
                    let candidate = Path::new(base).join(name.as_ref()).display().to_string();
                    if !result.contains(&candidate) {
                        result.push(candidate);
                    }
                }
            }
        }
        result
    }
}

#[derive(Debug, Deserialize)]
struct CatalogDocument {
    #[serde(default)]
    app: Vec<toml::Value>,
}

pub fn load_catalog(path: &Path, errors: &mut Vec<String>) -> Vec<App> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            errors.push(format!("{}: {error}", path.display()));
            return Vec::new();
        }
    };
    let document: CatalogDocument = match toml::from_str(&text) {
        Ok(document) => document,
        Err(error) => {
            errors.push(format!("{}: {error}", path.display()));
            return Vec::new();
        }
    };
    if document.app.is_empty() {
        errors.push(format!(
            "{}: expected at least one [[app]] entry",
            path.display()
        ));
        return Vec::new();
    }
    let mut apps = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (index, entry) in document.app.iter().enumerate() {
        let index = index + 1;
        let table = match entry.as_table() {
            Some(table) => table,
            None => {
                errors.push(format!("applications.toml: app #{index} must be a table"));
                continue;
            }
        };
        let name = table
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if name.is_empty()
            || !name
                .chars()
                .next()
                .map(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
                .unwrap_or(false)
            || !name
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
        {
            errors.push(format!(
                "applications.toml: app #{index} has an invalid name"
            ));
            continue;
        }
        if !seen.insert(name.to_string()) {
            errors.push(format!("applications.toml: duplicate app {name:?}"));
            continue;
        }
        let kind = table
            .get("kind")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if !APP_KINDS.contains(&kind) {
            errors.push(format!(
                "applications.toml: {name}.kind must be one of: {}",
                APP_KINDS.join(", ")
            ));
            continue;
        }
        let package = table
            .get("package")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if kind != "manual" && package.is_empty() {
            errors.push(format!(
                "applications.toml: {name}.package is required for {kind}"
            ));
        }
        let tiers = string_list(table, name, "tiers", false, errors);
        if tiers.iter().any(|tier| !TIERS.contains(&tier.as_str())) {
            errors.push(format!(
                "applications.toml: {name}.tiers must only contain {}",
                TIERS.join(", ")
            ));
        }
        let args = string_list(table, name, "args", true, errors);
        let synonyms = string_list(table, name, "synonyms", false, errors);
        let detect_paths = string_list(table, name, "detect_paths", true, errors);

        apps.push(App {
            name: name.to_string(),
            kind: kind.to_string(),
            package: package.to_string(),
            command: table
                .get("command")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            app_path: table
                .get("app_path")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            detect_paths,
            tiers: tiers
                .into_iter()
                .filter(|tier| TIERS.contains(&tier.as_str()))
                .collect(),
            category: table
                .get("category")
                .and_then(|value| value.as_str())
                .unwrap_or("Tools")
                .to_string(),
            description: table
                .get("description")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            url: table
                .get("url")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            note: table
                .get("note")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            ignore_scripts: table
                .get("ignore_scripts")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            args,
            synonyms,
        });
    }
    apps
}

fn string_list(
    table: &toml::map::Map<String, toml::Value>,
    name: &str,
    key: &str,
    required: bool,
    errors: &mut Vec<String>,
) -> Vec<String> {
    match table.get(key) {
        None => Vec::new(),
        Some(value) => match value.as_array() {
            Some(items) if items.iter().all(|item| item.as_str().is_some()) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => {
                if required {
                    errors.push(format!(
                        "applications.toml: {name}.{key} must be an array of strings"
                    ));
                }
                Vec::new()
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_parses_and_names_are_unique() {
        let root = paths::repo_root();
        let mut errors = Vec::new();
        let apps = load_catalog(&root.join("config/applications.toml"), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(apps.len() > 20);
        let names: std::collections::HashSet<_> = apps.iter().map(|app| &app.name).collect();
        assert_eq!(names.len(), apps.len());
    }

    #[test]
    fn invalid_kind_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("catalog.toml");
        std::fs::write(
            &path,
            "[[app]]\nname = \"x\"\nkind = \"magic\"\npackage = \"x\"\n",
        )
        .unwrap();
        let mut errors = Vec::new();
        let apps = load_catalog(&path, &mut errors);
        assert!(apps.is_empty());
        assert!(!errors.is_empty());
    }
}
