//! CLI compatibility tests. Every process gets an isolated HOME/XDG tree.

use std::path::Path;
use std::process::Command;

fn dotbat(home: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_dotbat"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("ORRERY_BIN_DIR", home.join("bin"))
        .env("NO_COLOR", "1")
        .env("ORRERY_ROOT", env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap()
}

/// A user config that selects a tier but disables every catalog application,
/// so installer tests never invoke Homebrew or npm.
fn disabled_apps_config(tier: &str) -> String {
    let catalog = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("config/applications.toml"),
    )
    .unwrap();
    let names: Vec<&str> = catalog
        .lines()
        .filter_map(|line| line.strip_prefix("name = \""))
        .filter_map(|line| line.strip_suffix('"'))
        .collect();
    let mut config = format!("[profile]\ntier = \"{tier}\"\n\n[applications]\n");
    for name in names {
        config.push_str(&format!("{name} = false\n"));
    }
    config
}

#[test]
fn version_help_and_default() {
    let dir = tempfile::tempdir().unwrap();
    let version = dotbat(dir.path(), &["--version"]);
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains("1.1.0"));
    let help = dotbat(dir.path(), &["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("doctor"));
    let default = dotbat(dir.path(), &[]);
    assert!(default.status.success());
    assert!(String::from_utf8_lossy(&default.stdout).contains("dotbat doctor"));
}

#[test]
fn config_validate_show_and_path() {
    let dir = tempfile::tempdir().unwrap();
    let valid = dotbat(dir.path(), &["config", "--validate"]);
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );
    assert!(String::from_utf8_lossy(&valid.stdout).contains("valid"));
    let shown = dotbat(dir.path(), &["config", "--show"]);
    assert!(shown.status.success());
    let data: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(data["profile"]["tier"], "standard");
    assert!(data["applications"]["ghostty"].is_boolean());
    let path = dotbat(dir.path(), &["config", "--path"]);
    assert!(path.status.success());
    assert_eq!(
        String::from_utf8_lossy(&path.stdout).trim(),
        dir.path()
            .join("config/orrery/orrery.toml")
            .display()
            .to_string()
    );
}

#[test]
fn apps_lists_and_filters() {
    let dir = tempfile::tempdir().unwrap();
    let all = dotbat(dir.path(), &["apps", "--all"]);
    assert!(
        all.status.success(),
        "{}",
        String::from_utf8_lossy(&all.stderr)
    );
    let all_text = String::from_utf8_lossy(&all.stdout);
    assert!(all_text.contains("git"));
    assert!(all_text.contains("icey"));
    let active = dotbat(dir.path(), &["apps"]);
    assert!(!String::from_utf8_lossy(&active.stdout).contains("icey"));
    let json = dotbat(dir.path(), &["apps", "--json"]);
    let payload: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let names: Vec<&str> = payload
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"git"));
    assert!(!names.contains(&"icey"));
}

#[test]
fn install_dry_run_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    std::fs::write(home.join(".zshrc"), "export SAFE=yes\n").unwrap();
    let result = dotbat(home, &["install", "--minimal", "--dry-run"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("Dry run complete"));
    assert_eq!(
        std::fs::read_to_string(home.join(".zshrc")).unwrap(),
        "export SAFE=yes\n"
    );
    assert!(!home.join("bin/dotbat").exists());
    assert!(!home.join("state/orrery/state.json").exists());
}

#[test]
fn real_install_in_temp_home() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    // Disable every application so no package manager is invoked.
    let config_dir = home.join("config/orrery");
    std::fs::create_dir_all(&config_dir).unwrap();
    let catalog = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("config/applications.toml"),
    )
    .unwrap();
    let names: Vec<&str> = catalog
        .lines()
        .filter_map(|line| line.strip_prefix("name = \""))
        .filter_map(|line| line.strip_suffix('"'))
        .collect();
    let mut overrides = String::from("[profile]\ntier = \"minimal\"\n\n[applications]\n");
    for name in names {
        overrides.push_str(&format!("{name} = false\n"));
    }
    std::fs::write(config_dir.join("orrery.toml"), overrides).unwrap();
    std::fs::write(home.join(".zshrc"), "export USER_LINE=1\n").unwrap();

    let result = dotbat(home, &["install", "--minimal"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.contains(".Bat install complete"), "{stdout}");
    let zshrc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
    assert!(zshrc.starts_with("export USER_LINE=1\n"));
    assert!(zshrc.contains("# >>> orrery initialize >>>"));
    assert!(std::fs::symlink_metadata(home.join(".tmux.conf"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(std::fs::symlink_metadata(home.join("bin/dotbat"))
        .unwrap()
        .file_type()
        .is_symlink());
    let state: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(home.join("state/orrery/state.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(state["tier"], "minimal");

    let second = dotbat(home, &["install", "--minimal"]);
    assert!(second.status.success());
    assert!(String::from_utf8_lossy(&second.stdout).contains("up to date"));
}

#[test]
fn new_projects_backups_and_restore_missing() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let first = dotbat(home, &["new", "demo-project"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(home.join("Projects/demo-project").is_dir());
    let projects = dotbat(home, &["projects", "--path"]);
    assert!(String::from_utf8_lossy(&projects.stdout).contains("demo-project"));
    let backups = dotbat(home, &["backups"]);
    assert!(String::from_utf8_lossy(&backups.stdout).contains("No backups"));
    let missing = dotbat(home, &["restore", "does-not-exist"]);
    assert_eq!(missing.status.code(), Some(1));
}

#[test]
fn setup_refuses_non_interactive_input() {
    let dir = tempfile::tempdir().unwrap();
    let output = dotbat(dir.path(), &["setup"]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("interactive terminal"));
}

#[test]
fn restore_returns_the_original_file() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let config_dir = home.join("config/orrery");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("orrery.toml"),
        disabled_apps_config("minimal"),
    )
    .unwrap();
    std::fs::write(home.join(".tmux.conf"), "original tmux config\n").unwrap();
    let install = dotbat(home, &["install", "--minimal"]);
    assert!(install.status.success());
    assert!(std::fs::symlink_metadata(home.join(".tmux.conf"))
        .unwrap()
        .file_type()
        .is_symlink());

    let manifest_path = std::fs::read_dir(home.join("state/orrery/backups"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("manifest.json"))
        .find(|path| path.is_file())
        .expect("backup manifest");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).unwrap()).unwrap();
    let id = manifest["id"].as_str().unwrap();

    let restore = dotbat(home, &["restore", id]);
    assert!(
        restore.status.success(),
        "{}",
        String::from_utf8_lossy(&restore.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(home.join(".tmux.conf")).unwrap(),
        "original tmux config\n"
    );
}

#[test]
fn invalid_config_exits_two() {
    let dir = tempfile::tempdir().unwrap();
    let config_dir = dir.path().join("config/orrery");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("orrery.toml"),
        "[profile]\ntier = \"ultra\"\n",
    )
    .unwrap();
    let output = dotbat(dir.path(), &["config", "--validate"]);
    assert_eq!(output.status.code(), Some(2));
}
