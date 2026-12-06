//! PTY-level test for the interactive setup wizard.
//!
//! Uses `expect` when available. The test is skipped (not failed) on systems
//! without expect, so a developer machine without it still runs the rest of
//! the suite. CI installs expect on Linux and macOS runners provide it.

use std::path::Path;
use std::process::Command;

fn expect_available() -> bool {
    Command::new("expect")
        .arg("-v")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn setup_wizard_saves_preferences_without_clobbering_config() {
    if !expect_available() {
        eprintln!("skipping PTY test: expect is not installed");
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let config_dir = home.join("config/orrery");
    std::fs::create_dir_all(&config_dir).unwrap();

    // Disable every application so the install step never invokes Homebrew or
    // npm, and include a custom key that the wizard must preserve.
    let catalog = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("config/applications.toml"),
    )
    .unwrap();
    let names: Vec<&str> = catalog
        .lines()
        .filter_map(|line| line.strip_prefix("name = \""))
        .filter_map(|line| line.strip_suffix('"'))
        .collect();
    let mut user_config = String::from(
        "[profile]\ntier = \"standard\"\nname = \"Keep Me\"\n\n[custom]\nkeep = true\n\n[applications]\n",
    );
    for name in names {
        user_config.push_str(&format!("{name} = false\n"));
    }
    std::fs::write(config_dir.join("orrery.toml"), user_config).unwrap();

    let script = dir.path().join("setup.expect");
    std::fs::write(
        &script,
        r#"
set timeout 30
log_user 1
spawn $env(DOTBAT_BIN) setup
expect "Profile"
send "1\r"
expect "Theme"
send "2\r"
expect "Neovim profile"
send "\r"
expect "Coding agent"
send "\r"
expect "Work projects directory"
send "$env(HOME)/WorkProjects\r"
expect "School projects directory"
send "\r"
expect "Personal projects directory"
send "\r"
expect "Save these preferences and install now?"
send "y\r"
expect ".Bat install complete"
expect eof
catch wait result
exit [lindex $result 3]
"#,
    )
    .unwrap();

    let output = Command::new("expect")
        .arg("-f")
        .arg(&script)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("ORRERY_BIN_DIR", home.join("bin"))
        .env("ORRERY_ROOT", env!("CARGO_MANIFEST_DIR"))
        .env("DOTBAT_BIN", env!("CARGO_BIN_EXE_dotbat"))
        .env("NO_COLOR", "1")
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "expect failed\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );

    let saved: toml::Value =
        toml::from_str(&std::fs::read_to_string(config_dir.join("orrery.toml")).unwrap()).unwrap();
    assert_eq!(saved["profile"]["tier"].as_str(), Some("minimal"));
    assert_eq!(saved["profile"]["name"].as_str(), Some("Keep Me"));
    assert_eq!(saved["custom"]["keep"].as_bool(), Some(true));
    assert_eq!(
        saved["appearance"]["theme"].as_str(),
        Some("bat-ultraviolet")
    );
    assert_eq!(
        saved["workspaces"]["work"].as_str(),
        Some(home.join("WorkProjects").to_string_lossy().as_ref())
    );
    let projects = saved["paths"]["projects"].as_array().unwrap();
    assert!(projects
        .iter()
        .any(|value| value.as_str() == Some(home.join("WorkProjects").to_string_lossy().as_ref())));
}
