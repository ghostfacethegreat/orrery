//! Filesystem locations and environment resolution.
//!
//! Both the legacy `ORRERY_*` variables and the new `DOTBAT_*` names are
//! accepted so existing installations keep working.

use std::env;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
    pub repo: PathBuf,
    pub config_dir: PathBuf,
    pub state_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub state_file: PathBuf,
    pub bin_dir: PathBuf,
    pub local_data: PathBuf,
}

impl Paths {
    pub fn resolve() -> Self {
        let home = home_dir();
        let repo = repo_root();

        let config_base = env_path("XDG_CONFIG_HOME", home.join(".config"));
        // New installations live under `dotbat`. Detection is based on the
        // user config *file*, not directory existence: if a legacy
        // `orrery.toml` exists and no `dotbat.toml` does, the legacy
        // location keeps winning so upgrades (and users who happen to have
        // created an empty `dotbat` directory) never lose settings.
        let dotbat_config_dir = config_base.join("dotbat");
        let legacy_config_dir = config_base.join("orrery");
        let config_dir = if dotbat_config_dir.join("dotbat.toml").exists()
            || !legacy_config_dir.join("orrery.toml").exists()
        {
            dotbat_config_dir
        } else {
            legacy_config_dir
        };

        let state_dir = if let Some(value) =
            env_value("DOTBAT_STATE_HOME").or_else(|| env_value("ORRERY_STATE_HOME"))
        {
            expand(&value)
        } else if let Some(value) = env_value("XDG_STATE_HOME") {
            pick_state_dir(&expand(&value))
        } else {
            pick_state_dir(&home.join(".local/state"))
        };

        let bin_dir = env_value("DOTBAT_BIN_DIR")
            .or_else(|| env_value("ORRERY_BIN_DIR"))
            .map(|value| expand(&value))
            .unwrap_or_else(|| home.join(".local/bin"));

        let local_data = env_value("XDG_DATA_HOME")
            .map(|value| expand(&value))
            .unwrap_or_else(|| home.join(".local/share"));

        Self {
            logs_dir: state_dir.join("logs"),
            backups_dir: state_dir.join("backups"),
            state_file: state_dir.join("state.json"),
            home,
            repo,
            config_dir,
            state_dir,
            bin_dir,
            local_data,
        }
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for path in [
            &self.state_dir,
            &self.logs_dir,
            &self.backups_dir,
            &self.config_dir,
        ] {
            std::fs::create_dir_all(path)?;
        }
        Ok(())
    }

    pub fn user_config(&self) -> PathBuf {
        if let Some(value) = env_value("DOTBAT_CONFIG").or_else(|| env_value("ORRERY_CONFIG")) {
            return expand(&value);
        }
        // Prefer the .Bat file name wherever a config already exists;
        // keep reading legacy `orrery.toml` files (in either directory)
        // so existing user configs are honoured. Only when nothing exists
        // yet do we point at the new location.
        let config_base = self
            .config_dir
            .parent()
            .unwrap_or(&self.config_dir)
            .to_path_buf();
        let candidates = [
            config_base.join("dotbat").join("dotbat.toml"),
            config_base.join("orrery").join("orrery.toml"),
            config_base.join("dotbat").join("orrery.toml"),
            config_base.join("orrery").join("dotbat.toml"),
        ];
        for candidate in &candidates {
            if candidate.exists() {
                return candidate.clone();
            }
        }
        self.config_dir.join("dotbat.toml")
    }

    pub fn log_file(&self, name: &str) -> PathBuf {
        self.logs_dir
            .join(format!("{name}-{}.log", timestamp_compact()))
    }
}

/// Choose the state directory under `base`: the .Bat directory normally,
/// but a legacy `orrery` tree that already holds state (state.json or
/// backups) keeps winning so existing backups stay visible.
fn pick_state_dir(base: &Path) -> PathBuf {
    let modern = base.join("dotbat");
    let legacy = base.join("orrery");
    let has_state = |dir: &Path| dir.join("state.json").exists() || dir.join("backups").is_dir();
    if has_state(&modern) || !has_state(&legacy) {
        modern
    } else {
        legacy
    }
}

pub fn home_dir() -> PathBuf {
    env_value("HOME")
        .map(|value| expand(&value))
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn repo_root() -> PathBuf {
    if let Some(value) = env_value("DOTBAT_ROOT").or_else(|| env_value("ORRERY_ROOT")) {
        return expand(&value);
    }
    if let Ok(exe) = env::current_exe() {
        // `current_exe` may be the unresolved symlink path
        // (~/.local/bin/dotbat, which is how the installer links the CLI);
        // canonicalising first lets find_checkout see the real install
        // directory regardless of the caller's working directory.
        let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
        if let Some(found) = find_checkout(&exe) {
            return found;
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if let Some(found) = find_checkout(&cwd) {
            return found;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn find_checkout(start: &Path) -> Option<PathBuf> {
    let mut current = if start.is_dir() {
        start.to_path_buf()
    } else {
        start.parent()?.to_path_buf()
    };
    loop {
        if current.join("config/applications.toml").is_file() {
            return Some(current);
        }
        if !current.pop() {
            return None;
        }
    }
}

pub fn env_value(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

pub fn env_path(name: &str, default: PathBuf) -> PathBuf {
    env_value(name)
        .map(|value| expand(&value))
        .unwrap_or(default)
}

/// Expand `~` and `$VAR` references, then make the path absolute.
pub fn expand(input: &str) -> PathBuf {
    let mut text = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '~' && index == 0 {
            text.push_str(&home_dir().to_string_lossy());
            index += 1;
        } else if ch == '$' {
            let mut end = index + 1;
            if end < chars.len() && chars[end] == '{' {
                end += 1;
                while end < chars.len() && chars[end] != '}' {
                    end += 1;
                }
                let name: String = chars[index + 2..end].iter().collect();
                if let Ok(value) = env::var(&name) {
                    text.push_str(&value);
                }
                index = (end + 1).min(chars.len());
            } else {
                while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_')
                {
                    end += 1;
                }
                let name: String = chars[index + 1..end].iter().collect();
                if let Ok(value) = env::var(&name) {
                    text.push_str(&value);
                }
                index = end;
            }
        } else {
            text.push(ch);
            index += 1;
        }
    }
    let path = PathBuf::from(text);
    if path.is_absolute() {
        path
    } else {
        env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("/"))
            .join(path)
    }
}

pub fn timestamp_compact() -> String {
    // Local time without pulling in a date crate: shell-free `date`.
    let output = std::process::Command::new("date")
        .arg("+%Y%m%d-%H%M%S")
        .output();
    match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => "00000000-000000".to_string(),
    }
}

pub fn timestamp_iso() -> String {
    let output = std::process::Command::new("date")
        .arg("+%Y-%m-%dT%H:%M:%S%z")
        .output();
    match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_understands_home() {
        let expanded = expand("~/Projects");
        assert!(expanded.is_absolute());
        assert!(expanded.to_string_lossy().ends_with("/Projects"));
    }

    #[cfg(unix)]
    #[test]
    fn checkout_discovery_follows_symlinked_executable() {
        // Mirrors the installed layout: ~/.local/bin/dotbat is a symlink
        // into the install tree; discovery must resolve it (the bug that
        // made `dotbat doctor` fail with a baked-in build path).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("share/dotbat");
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(root.join("config/applications.toml"), "").unwrap();
        let real_bin = root.join("dotbat");
        std::fs::write(&real_bin, "binary").unwrap();
        let link_dir = dir.path().join("bin");
        std::fs::create_dir_all(&link_dir).unwrap();
        let link = link_dir.join("dotbat");
        std::os::unix::fs::symlink(&real_bin, &link).unwrap();

        let resolved = std::fs::canonicalize(&link).unwrap();
        let found = find_checkout(&resolved).expect("checkout via symlink");
        assert_eq!(
            std::fs::canonicalize(&found).unwrap(),
            std::fs::canonicalize(&root).unwrap()
        );
        // The unresolved symlink path alone must not be trusted.
        assert_ne!(
            find_checkout(&link),
            Some(std::fs::canonicalize(&root).unwrap())
        );
    }
}
