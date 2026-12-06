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
            .join("config/dotbat/dotbat.toml")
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
    assert!(!home.join("state/dotbat/state.json").exists());
}

#[test]
fn real_install_in_temp_home() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    // Disable every application so no package manager is invoked.
    let config_dir = home.join("config/dotbat");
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
    std::fs::write(config_dir.join("dotbat.toml"), overrides).unwrap();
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
    assert!(zshrc.contains("# >>> dotbat initialize >>>"));
    assert!(std::fs::symlink_metadata(home.join(".tmux.conf"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(std::fs::symlink_metadata(home.join("bin/dotbat"))
        .unwrap()
        .file_type()
        .is_symlink());
    let state: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(home.join("state/dotbat/state.json")).unwrap(),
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
    let config_dir = home.join("config/dotbat");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("dotbat.toml"),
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

    let manifest_path = std::fs::read_dir(home.join("state/dotbat/backups"))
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
    let config_dir = dir.path().join("config/dotbat");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("dotbat.toml"),
        "[profile]\ntier = \"ultra\"\n",
    )
    .unwrap();
    let output = dotbat(dir.path(), &["config", "--validate"]);
    assert_eq!(output.status.code(), Some(2));
}

/// Install into a temp home with every application disabled (plus a marker
/// user line in .zshrc) so no package manager is ever invoked.
fn install_disabled(home: &Path) {
    let config_dir = home.join("config/dotbat");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("dotbat.toml"),
        disabled_apps_config("minimal"),
    )
    .unwrap();
    std::fs::write(home.join(".zshrc"), "export USER_LINE=1\n").unwrap();
    let result = dotbat(home, &["install", "--minimal"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn theme_and_profile_switching_persist() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    install_disabled(home);

    let listed = dotbat(home, &["theme"]);
    assert!(listed.status.success());
    let listed_text = String::from_utf8_lossy(&listed.stdout);
    assert!(listed_text.contains("bat-midnight"), "{listed_text}");
    assert!(listed_text.contains("bat-ice"), "{listed_text}");

    let switched = dotbat(home, &["theme", "bat-ice"]);
    assert!(
        switched.status.success(),
        "{}",
        String::from_utf8_lossy(&switched.stderr)
    );
    let shown = dotbat(home, &["config", "--show"]);
    let data: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(data["theme"], "bat-ice");
    // The managed starship link now points at the new theme file.
    let target = std::fs::read_link(home.join(".config/starship.toml")).unwrap();
    assert!(
        target.to_string_lossy().ends_with("bat-ice.toml"),
        "{target:?}"
    );

    let bogus = dotbat(home, &["theme", "no-such-theme"]);
    assert!(!bogus.status.success());

    let profiles = dotbat(home, &["profile"]);
    assert!(profiles.status.success());
    let profiles_text = String::from_utf8_lossy(&profiles.stdout);
    assert!(profiles_text.contains("minimal"), "{profiles_text}");
    assert!(profiles_text.contains("full"), "{profiles_text}");

    let switched_profile = dotbat(home, &["profile", "full"]);
    assert!(switched_profile.status.success());
    let shown = dotbat(home, &["config", "--show"]);
    let data: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(data["profile"]["tier"], "full");

    // --apply reconciles immediately (all apps disabled in this config, so
    // no package manager is invoked) and records the tier in state.
    let applied = dotbat(home, &["profile", "minimal", "--apply"]);
    assert!(
        applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    let state: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(home.join("state/dotbat/state.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(state["tier"], "minimal");

    let bogus = dotbat(home, &["profile", "ultra"]);
    assert!(!bogus.status.success());
}

#[test]
fn tools_and_init_aliases() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let tools = dotbat(home, &["tools", "--all"]);
    assert!(
        tools.status.success(),
        "{}",
        String::from_utf8_lossy(&tools.stderr)
    );
    assert!(String::from_utf8_lossy(&tools.stdout).contains("git"));

    let init = dotbat(home, &["init"]);
    assert_eq!(init.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&init.stdout).contains("interactive terminal"));
}

#[test]
fn backup_then_uninstall_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    install_disabled(home);
    assert!(std::fs::symlink_metadata(home.join(".tmux.conf"))
        .unwrap()
        .file_type()
        .is_symlink());

    let backup = dotbat(home, &["backup"]);
    assert!(
        backup.status.success(),
        "{}",
        String::from_utf8_lossy(&backup.stderr)
    );
    assert!(String::from_utf8_lossy(&backup.stdout).contains("Backup"));
    // Manual backup copies; managed links stay in place.
    assert!(std::fs::symlink_metadata(home.join(".tmux.conf"))
        .unwrap()
        .file_type()
        .is_symlink());
    let listed = dotbat(home, &["backups"]);
    assert!(!String::from_utf8_lossy(&listed.stdout).contains("No backups found"));

    let dry = dotbat(home, &["uninstall", "--dry-run"]);
    assert!(dry.status.success());
    assert!(home.join(".tmux.conf").exists());

    let gone = dotbat(home, &["uninstall"]);
    assert!(
        gone.status.success(),
        "{}",
        String::from_utf8_lossy(&gone.stderr)
    );
    assert!(std::fs::symlink_metadata(home.join(".tmux.conf")).is_err());
    assert!(std::fs::symlink_metadata(home.join("bin/dotbat")).is_err());
    let zshrc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
    assert!(zshrc.contains("export USER_LINE=1"));
    assert!(!zshrc.contains("initialize"));
    // User config and backups are preserved by uninstall.
    assert!(home.join("config/dotbat/dotbat.toml").exists());

    let again = dotbat(home, &["uninstall"]);
    assert!(again.status.success());
    assert!(String::from_utf8_lossy(&again.stdout).contains("Nothing"));
}

#[test]
fn legacy_config_wins_even_when_dotbat_dir_exists() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    // An (empty) dotbat directory must not shadow a real legacy config.
    std::fs::create_dir_all(home.join("config/dotbat")).unwrap();
    let legacy_dir = home.join("config/orrery");
    std::fs::create_dir_all(&legacy_dir).unwrap();
    std::fs::write(
        legacy_dir.join("orrery.toml"),
        disabled_apps_config("minimal"),
    )
    .unwrap();
    let path = dotbat(home, &["config", "--path"]);
    assert_eq!(
        String::from_utf8_lossy(&path.stdout).trim(),
        legacy_dir.join("orrery.toml").display().to_string()
    );
}

#[test]
fn theme_switch_leaves_regular_starship_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    install_disabled(home);
    // Replace the managed link with a regular user file.
    let starship = home.join(".config/starship.toml");
    std::fs::remove_file(&starship).unwrap();
    std::fs::write(&starship, "mine = true\n").unwrap();
    let switched = dotbat(home, &["theme", "bat-ice"]);
    assert!(switched.status.success());
    // Config changed, but the user's regular file is untouched.
    assert_eq!(std::fs::read_to_string(&starship).unwrap(), "mine = true\n");
    let shown = dotbat(home, &["config", "--show"]);
    let data: serde_json::Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(data["theme"], "bat-ice");
}

#[test]
fn uninstall_removes_dangling_legacy_cli_link() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    install_disabled(home);
    // Legacy ~/.local/bin/orrery pointed at the removed bin/orrery launcher.
    let legacy_link = home.join("bin/orrery");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("bin/orrery"),
        &legacy_link,
    )
    .unwrap();
    assert!(std::fs::symlink_metadata(&legacy_link).is_ok());
    let gone = dotbat(home, &["uninstall"]);
    assert!(gone.status.success());
    assert!(std::fs::symlink_metadata(&legacy_link).is_err());
}

#[test]
fn packaged_tarball_layout_links_the_native_binary() {
    // Simulate the release tarball: binary at the package root next to
    // config/ and dotfiles/, no target/ directory.
    let stage = tempfile::tempdir().unwrap();
    let root = stage.path();
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir_name in ["config", "dotfiles"] {
        let src = manifest.join(dir_name);
        let dst = root.join(dir_name);
        std::fs::create_dir_all(&dst).unwrap();
        fn copy_dir(src: &Path, dst: &Path) {
            for entry in std::fs::read_dir(src).unwrap() {
                let entry = entry.unwrap();
                let target = dst.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    std::fs::create_dir_all(&target).unwrap();
                    copy_dir(&entry.path(), &target);
                } else {
                    std::fs::copy(entry.path(), &target).unwrap();
                }
            }
        }
        copy_dir(&src, &dst);
    }
    let packaged = root.join("dotbat");
    std::fs::copy(env!("CARGO_BIN_EXE_dotbat"), &packaged).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&packaged, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    let home_dir = tempfile::tempdir().unwrap();
    let home = home_dir.path();
    let config_dir = home.join("config/dotbat");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("dotbat.toml"),
        disabled_apps_config("minimal"),
    )
    .unwrap();
    let output = Command::new(&packaged)
        .args(["install", "--minimal"])
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("DOTBAT_BIN_DIR", home.join("bin"))
        .env("DOTBAT_ROOT", root)
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let linked = std::fs::canonicalize(home.join("bin/dotbat")).unwrap();
    assert_eq!(linked, std::fs::canonicalize(&packaged).unwrap());
}

#[test]
fn banner_is_seeded_mono_and_stacked_when_narrow() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();

    let first = dotbat(
        home,
        &["banner", "--seed", "42", "--color", "mono", "--art-only"],
    );
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = dotbat(
        home,
        &["banner", "--seed", "42", "--color", "mono", "--art-only"],
    );
    assert_eq!(
        first.stdout, second.stdout,
        "seeded banner must be reproducible"
    );
    let text = String::from_utf8_lossy(&first.stdout);
    assert!(text.contains('█'), "{text}");
    assert!(!text.contains('\u{1b}'), "mono banner must have no escapes");

    // Different seed, different artwork.
    let other = dotbat(
        home,
        &["banner", "--seed", "7", "--color", "mono", "--art-only"],
    );
    assert_ne!(first.stdout, other.stdout);

    // Narrow width stacks the system panel below the artwork.
    let narrow = dotbat(
        home,
        &["banner", "--seed", "42", "--color", "mono", "--width", "44"],
    );
    assert!(narrow.status.success());
    let narrow_text = String::from_utf8_lossy(&narrow.stdout);
    assert!(narrow_text.contains("SYSTEM"), "{narrow_text}");
    assert!(narrow_text.contains("Profile"), "{narrow_text}");
    let profile_at = narrow_text.find("Profile").unwrap();
    let art_at = narrow_text.find('█').unwrap();
    assert!(profile_at > art_at);
}

#[test]
fn banner_truecolor_emits_escapes_without_no_color() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let output = Command::new(env!("CARGO_BIN_EXE_dotbat"))
        .args([
            "banner",
            "--seed",
            "42",
            "--color",
            "truecolor",
            "--art-only",
        ])
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("ORRERY_ROOT", env!("CARGO_MANIFEST_DIR"))
        .env_remove("NO_COLOR")
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("\u{1b}[38;2;"),
        "expected truecolor escapes: {text:?}"
    );
}

#[test]
fn banner_disabled_by_config_prints_nothing_unless_forced() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let config_dir = home.join("config/dotbat");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("dotbat.toml"),
        "[appearance]\nbanner = false\n",
    )
    .unwrap();
    let quiet = dotbat(home, &["banner", "--seed", "42", "--color", "mono"]);
    assert!(quiet.status.success());
    assert!(
        quiet.stdout.is_empty(),
        "disabled banner must print nothing"
    );
    let forced = dotbat(
        home,
        &["banner", "--seed", "42", "--color", "mono", "--force"],
    );
    assert!(forced.status.success());
    assert!(String::from_utf8_lossy(&forced.stdout).contains('█'));
}

#[test]
fn system_json_reports_detected_fields() {
    let dir = tempfile::tempdir().unwrap();
    let output = dotbat(dir.path(), &["system", "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data[".BAT"]["Profile"], "standard");
    assert_eq!(data[".BAT"]["Theme"], "bat-midnight");
    assert!(data["SYSTEM"]["OS"].as_str().is_some_and(|v| !v.is_empty()));
    assert!(data["HARDWARE"]["CPU"]
        .as_str()
        .is_some_and(|v| !v.is_empty()));
}

#[test]
fn completions_cover_supported_shells() {
    let dir = tempfile::tempdir().unwrap();
    for shell in ["zsh", "bash", "fish"] {
        let out = dotbat(dir.path(), &["completions", shell]);
        assert!(out.status.success(), "{shell}");
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("dotbat"),
            "{shell}"
        );
    }
    let zsh = dotbat(dir.path(), &["completions", "zsh"]);
    assert!(String::from_utf8_lossy(&zsh.stdout).contains("#compdef dotbat"));
    let bogus = dotbat(dir.path(), &["completions", "powershell"]);
    assert!(!bogus.status.success());
}

#[test]
fn legacy_config_and_block_are_honoured() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    // Pre-rebrand layout: ~/.config/orrery/orrery.toml + legacy shell block.
    let config_dir = home.join("config/orrery");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("orrery.toml"),
        disabled_apps_config("minimal"),
    )
    .unwrap();
    std::fs::create_dir_all(home.join("state/orrery/backups")).unwrap();
    std::fs::write(
        home.join(".zshrc"),
        "export USER_LINE=1\n# >>> orrery initialize >>>\nold managed content\n# <<< orrery initialize <<<\n",
    )
    .unwrap();

    let path = dotbat(home, &["config", "--path"]);
    assert_eq!(
        String::from_utf8_lossy(&path.stdout).trim(),
        home.join("config/orrery/orrery.toml").display().to_string()
    );

    let install = dotbat(home, &["install", "--minimal"]);
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    let zshrc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
    assert!(zshrc.contains("export USER_LINE=1"));
    assert!(zshrc.contains("# >>> dotbat initialize >>>"));
    assert!(!zshrc.contains("orrery initialize"));
    assert!(home.join("state/orrery/state.json").exists());
}
