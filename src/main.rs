//! `dotbat` command-line entry point.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use serde_json::json;

use dotbat::backup;
use dotbat::brew::{self, Brew};
use dotbat::config::{Config, LoadOptions, THEMES, TIERS};
use dotbat::install::{self, InstallOptions};
use dotbat::paths::Paths;
use dotbat::projects;
use dotbat::state;
use dotbat::ui::{self, Style};
use dotbat::{PRODUCT, TAGLINE, VERSION};

#[derive(Debug, Parser)]
#[command(name = "dotbat", version = VERSION, about = ".Bat — customizable terminal workstation")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Install or reconcile the workstation
    Install {
        #[arg(long, conflicts_with_all = ["standard", "full"])]
        minimal: bool,
        #[arg(long, conflicts_with_all = ["minimal", "full"])]
        standard: bool,
        #[arg(long, conflicts_with_all = ["minimal", "standard"])]
        full: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        install_homebrew: bool,
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Check environment and configuration
    Doctor,
    /// Interactive first-run setup (alias: init)
    #[command(alias = "init")]
    Setup,
    /// Pull the latest .Bat and reconcile
    Update {
        #[arg(long)]
        dry_run: bool,
    },
    /// Show or validate configuration
    Config {
        #[arg(long)]
        show: bool,
        #[arg(long)]
        validate: bool,
        #[arg(long)]
        path: bool,
        #[arg(long)]
        edit: bool,
    },
    /// List applications and status (alias: tools)
    #[command(alias = "tools")]
    Apps {
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// List project directories
    Projects {
        #[arg(long)]
        path: bool,
    },
    /// Open a project or path
    Open {
        target: Option<String>,
        #[arg(long)]
        editor: Option<String>,
    },
    /// Create a project directory
    New {
        name: String,
        #[arg(long)]
        base: Option<PathBuf>,
    },
    /// List backups
    Backups,
    /// Back up the currently managed files
    Backup {
        #[arg(long)]
        dry_run: bool,
    },
    /// Show or switch the visual theme
    Theme { name: Option<String> },
    /// Show or switch the profile (tier)
    Profile {
        name: Option<String>,
        /// Reconcile the workstation after switching
        #[arg(long)]
        apply: bool,
    },
    /// Remove .Bat-managed files (packages, backups and user config are kept)
    Uninstall {
        #[arg(long)]
        dry_run: bool,
    },
    /// Print the procedural ASCII startup banner (artwork + system info).
    /// Prints nothing when disabled in config or when the config is
    /// invalid, so it is safe to call from shell startup.
    Banner {
        /// Reproducible artwork seed
        #[arg(long)]
        seed: Option<u64>,
        /// Colour mode: auto, truecolor, 256, ansi, mono
        #[arg(long)]
        color: Option<String>,
        /// Terminal width in columns (layout)
        #[arg(long)]
        width: Option<usize>,
        /// Artwork only, no system information panel
        #[arg(long)]
        art_only: bool,
        /// Print even when disabled in config
        #[arg(long)]
        force: bool,
    },
    /// Show detected system information
    System {
        #[arg(long)]
        json: bool,
    },
    /// Print shell completion script (zsh, bash or fish)
    Completions { shell: String },
    /// Restore a backup by id
    Restore {
        id: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Print version
    Version,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match dispatch(cli.command) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            let style = Style::detect();
            if let Some(config_error) = error.downcast_ref::<dotbat::config::ConfigError>() {
                ui::fail(&style, "Configuration error:");
                for message in &config_error.errors {
                    ui::info(&style, &format!("- {message}"));
                }
                ExitCode::from(2)
            } else {
                ui::fail(&style, &error.to_string());
                ExitCode::from(1)
            }
        }
    }
}

fn dispatch(command: Option<Commands>) -> Result<u8, Box<dyn std::error::Error>> {
    match command {
        None => {
            home();
            Ok(0)
        }
        Some(Commands::Install {
            minimal,
            standard,
            full,
            dry_run,
            install_homebrew,
            yes,
        }) => {
            let tier = if minimal {
                Some("minimal".to_string())
            } else if full {
                Some("full".to_string())
            } else if standard {
                Some("standard".to_string())
            } else {
                None
            };
            install::install(InstallOptions {
                tier,
                dry_run,
                install_homebrew,
                yes,
                root: None,
            })?;
            Ok(0)
        }
        Some(Commands::Doctor) => Ok(if dotbat::doctor::run()? { 0 } else { 1 }),
        Some(Commands::Setup) => dotbat::setup::run(),
        Some(Commands::Update { dry_run }) => update(dry_run),
        Some(Commands::Config {
            show,
            validate,
            path,
            edit,
        }) => config_command(show, validate, path, edit),
        Some(Commands::Apps { all, json }) => apps(all, json),
        Some(Commands::Projects { path }) => projects_command(path),
        Some(Commands::Open { target, editor }) => open(target, editor),
        Some(Commands::New { name, base }) => new(name, base),
        Some(Commands::Backups) => backups(),
        Some(Commands::Backup { dry_run }) => backup_now(dry_run),
        Some(Commands::Theme { name }) => theme_command(name),
        Some(Commands::Profile { name, apply }) => profile_command(name, apply),
        Some(Commands::Uninstall { dry_run }) => uninstall(dry_run),
        Some(Commands::Banner {
            seed,
            color,
            width,
            art_only,
            force,
        }) => banner_command(seed, color, width, art_only, force),
        Some(Commands::System { json }) => system_command(json),
        Some(Commands::Completions { shell }) => completions_command(&shell),
        Some(Commands::Restore { id, dry_run }) => restore(&id, dry_run),
        Some(Commands::Version) => {
            println!("dotbat {VERSION}");
            Ok(0)
        }
    }
}

fn home() {
    let style = Style::detect();
    ui::say("");
    ui::say(&format!(
        "{}  {}",
        style.heading(PRODUCT),
        style.muted(VERSION)
    ));
    ui::say(&format!("  {}", style.muted(TAGLINE)));
    ui::say("");
    let rows = [
        ("dotbat doctor", "Check your environment"),
        ("dotbat install", "Install or reconcile apps and dotfiles"),
        ("dotbat update", "Pull latest .Bat and reconcile"),
        ("dotbat config --show", "Inspect resolved configuration"),
        ("dotbat theme", "List or switch the visual theme"),
        ("dotbat profile", "List or switch the profile (tier)"),
        ("dotbat apps", "Show application status"),
        ("dotbat projects", "List configured projects"),
        ("dotbat open <name>", "Open a project in your editor"),
        ("dotbat banner", "Procedural startup banner preview"),
        ("dotbat system", "Detected system information"),
        ("dotbat uninstall", "Remove .Bat-managed files"),
    ];
    for (command, description) in rows {
        ui::say(&format!("  {:<24} {description}", style.accent(command)));
    }
    ui::say("");
}

fn load_config() -> Result<Config, Box<dyn std::error::Error>> {
    Ok(Config::load(LoadOptions::default())?)
}

fn update(dry_run: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    if !paths.repo.join(".git").is_dir() {
        return Err(format!("{} is not a git repository", paths.repo.display()).into());
    }
    let style = Style::detect();
    ui::say(&style.heading("Updating .Bat"));
    if dry_run {
        ui::info(
            &style,
            &format!("Would run: git -C {} pull --ff-only", paths.repo.display()),
        );
    } else {
        let status = Command::new("git")
            .args(["-C", &paths.repo.display().to_string(), "pull", "--ff-only"])
            .status()?;
        if !status.success() {
            return Err("git pull failed".into());
        }
        ui::ok(&style, "Repository updated");
        // Rebuild the native binary from the updated sources and hand off
        // to it, so reconcile/link steps never run (or re-link) a stale
        // binary. Falls back to running in-process if Cargo or the build
        // is unavailable.
        if which_cargo() {
            let build = Command::new("cargo")
                .args(["build", "--release", "--quiet"])
                .current_dir(&paths.repo)
                .status();
            if matches!(build, Ok(status) if status.success()) {
                let fresh = paths.repo.join("target/release/dotbat");
                let current = std::env::current_exe().unwrap_or_default();
                if fresh.is_file()
                    && fs::canonicalize(&fresh).ok() != fs::canonicalize(&current).ok()
                {
                    let status = Command::new(&fresh).arg("install").status()?;
                    return Ok(if status.success() { 0 } else { 1 });
                }
            } else {
                ui::warn(
                    &style,
                    "Rust rebuild after update failed; reconciling with the running binary",
                );
            }
        }
    }
    install::install(InstallOptions {
        dry_run,
        ..Default::default()
    })?;
    Ok(0)
}

fn which_cargo() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| dir.join("cargo").is_file())
}

fn config_command(
    show: bool,
    validate: bool,
    path: bool,
    edit: bool,
) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    if path {
        println!("{}", paths.user_config().display());
        return Ok(0);
    }
    if edit {
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .unwrap_or_else(|_| "vi".to_string());
        exec_editor(&editor, &paths.user_config())?;
        return Ok(0);
    }
    let config = load_config()?;
    let style = Style::detect();
    if validate || !show {
        ui::ok(&style, "Configuration is valid");
        ui::info(
            &style,
            &format!(
                "Sources: {}",
                config
                    .sources
                    .iter()
                    .map(|source| ui::display_path(source, &paths.home))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
        if !show {
            return Ok(0);
        }
    }
    println!("{}", serde_json::to_string_pretty(&config.to_json())?);
    Ok(0)
}

fn exec_editor(editor: &str, path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = Command::new(editor).arg(path).exec();
        Err(format!("could not run {editor}: {error}").into())
    }
    #[cfg(not(unix))]
    {
        let status = Command::new(editor).arg(path).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{editor} exited with {status}").into())
        }
    }
}

fn apps(all: bool, json_out: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let config = load_config()?;
    let brew = Brew::new();
    let mut rows = Vec::new();
    let mut payload = Vec::new();
    for selection in &config.selections {
        if !all && !selection.enabled {
            continue;
        }
        let present = brew::is_installed(&selection.app, Some(&brew));
        let status = if present {
            "present"
        } else if selection.enabled {
            "missing"
        } else {
            "off"
        };
        rows.push(vec![
            selection.app.name.clone(),
            selection.app.category.clone(),
            if selection.enabled { "on" } else { "off" }.to_string(),
            status.to_string(),
            selection.app.description.clone(),
        ]);
        payload.push(json!({
            "name": selection.app.name,
            "category": selection.app.category,
            "enabled": selection.enabled,
            "status": status,
            "description": selection.app.description,
        }));
    }
    if json_out {
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        ui::print_table(
            &["NAME", "CATEGORY", "ENABLED", "STATUS", "DESCRIPTION"],
            &rows,
        );
    }
    Ok(0)
}

fn projects_command(path_only: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let config = load_config()?;
    let paths = Paths::resolve();
    let found = projects::discover(&config.projects());
    if path_only {
        for path in found {
            println!("{}", path.display());
        }
        return Ok(0);
    }
    let style = Style::detect();
    if found.is_empty() {
        ui::warn(&style, "No projects found in configured directories");
        for base in config.projects() {
            ui::info(&style, &ui::display_path(&base, &paths.home));
        }
        return Ok(0);
    }
    for path in found {
        ui::say(&format!(
            "  {} {}",
            style.accent("◆"),
            ui::display_path(&path, &paths.home)
        ));
    }
    Ok(0)
}

fn open(target: Option<String>, editor: Option<String>) -> Result<u8, Box<dyn std::error::Error>> {
    let config = load_config()?;
    let target = target.ok_or("Usage: dotbat open <name-or-path>")?;
    projects::open(
        &target,
        editor.as_deref(),
        &config.visual_editor(),
        &config.projects(),
    )?;
    Ok(0)
}

fn new(name: String, base: Option<PathBuf>) -> Result<u8, Box<dyn std::error::Error>> {
    let config = load_config()?;
    let path = projects::create(&name, base.as_deref(), &config.projects())?;
    let style = Style::detect();
    ui::ok(&style, &format!("Created {}", path.display()));
    println!("{}", path.display());
    Ok(0)
}

fn backups() -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let style = Style::detect();
    let manifests = backup::list_backups(&paths);
    if manifests.is_empty() {
        ui::warn(&style, "No backups found");
        return Ok(0);
    }
    let rows: Vec<Vec<String>> = manifests
        .iter()
        .map(|manifest| {
            vec![
                manifest.id.clone(),
                manifest.created.clone(),
                manifest.note.clone(),
                manifest.entries.len().to_string(),
            ]
        })
        .collect();
    ui::print_table(&["ID", "CREATED", "NOTE", "ENTRIES"], &rows);
    Ok(0)
}

fn restore(id: &str, dry_run: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let style = Style::detect();
    if backup::find_backup(&paths, id).is_none() {
        return Err(format!("Backup not found: {id}").into());
    }
    for action in backup::restore(&paths, id, dry_run)
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?
    {
        ui::info(&style, &action);
    }
    ui::ok(
        &style,
        &format!(
            "Restore {}",
            if dry_run {
                "dry run complete"
            } else {
                "complete"
            }
        ),
    );
    Ok(0)
}

fn backup_now(dry_run: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let style = Style::detect();
    let (captured, directory) = install::backup_now(&paths, dry_run)?;
    if captured.is_empty() {
        ui::warn(&style, "No managed files found to back up");
        return Ok(0);
    }
    for path in &captured {
        ui::info(
            &style,
            &format!(
                "{} {}",
                if dry_run {
                    "would back up"
                } else {
                    "backed up"
                },
                ui::display_path(path, &paths.home)
            ),
        );
    }
    match directory {
        Some(directory) => ui::ok(
            &style,
            &format!(
                "Backup {} created ({} files)",
                directory.display(),
                captured.len()
            ),
        ),
        None => ui::ok(&style, "Dry run complete; nothing was copied"),
    }
    Ok(0)
}

fn theme_command(name: Option<String>) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let style = Style::detect();
    let config = load_config()?;
    let Some(name) = name else {
        ui::say(&style.heading("Themes"));
        for theme in THEMES {
            let marker = if *theme == config.theme() { "*" } else { " " };
            ui::say(&format!("  {marker} {theme}"));
        }
        ui::info(&style, "Switch with: dotbat theme <name>");
        return Ok(0);
    };
    if !THEMES.contains(&name.as_str()) {
        return Err(format!("Unknown theme '{name}'. Available: {}", THEMES.join(", ")).into());
    }
    dotbat::config::set_user_setting(
        &paths.user_config(),
        &paths.repo,
        "appearance",
        "theme",
        &name,
    )?;
    ui::ok(&style, &format!("Theme set to {name}"));
    repoint_starship_theme(&paths, &name, &style);
    Ok(0)
}

/// If `~/.config/starship.toml` is a .Bat-managed link, point it at the new
/// theme file (backing up the previous link target's backup entry first).
fn repoint_starship_theme(paths: &Paths, theme: &str, style: &Style) {
    let destination = paths.home.join(".config/starship.toml");
    let themed = paths
        .repo
        .join("dotfiles/starship/themes")
        .join(format!("{theme}.toml"));
    if !themed.is_file() {
        ui::warn(
            style,
            &format!("Theme file missing in checkout: {}", themed.display()),
        );
        return;
    }
    let Ok(metadata) = fs::symlink_metadata(&destination) else {
        ui::info(
            style,
            "Run `dotbat install` to link the themed prompt config",
        );
        return;
    };
    if !metadata.file_type().is_symlink() {
        ui::warn(
            style,
            "~/.config/starship.toml is not a .Bat link; leaving it unchanged",
        );
        return;
    }
    let Ok(current) = fs::canonicalize(&destination) else {
        ui::warn(
            style,
            "~/.config/starship.toml link target is missing; run `dotbat install`",
        );
        return;
    };
    let repo = fs::canonicalize(&paths.repo).unwrap_or_else(|_| paths.repo.clone());
    if current != repo && !current.starts_with(&repo) {
        ui::warn(
            style,
            "~/.config/starship.toml points outside this checkout; leaving it unchanged",
        );
        return;
    }
    let mut session = backup::BackupSession::new(paths, "theme", false);
    // Always finish the session so anything captured before a failure
    // still gets a manifest and stays restorable.
    let result = backup::link_path(&themed, &destination, &mut session, false);
    let finished = session.finish();
    match result {
        Ok(_) => {
            if let Err(error) = finished {
                ui::warn(
                    style,
                    &format!("Theme applied, but recording the backup failed: {error}"),
                );
            } else {
                ui::ok(style, &format!("Prompt theme applied: {theme}"));
            }
        }
        Err(error) => {
            let _ = finished;
            ui::warn(style, &format!("Could not repoint prompt config: {error}"));
        }
    }
}

fn profile_command(name: Option<String>, apply: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let style = Style::detect();
    let config = load_config()?;
    let Some(name) = name else {
        ui::say(&style.heading("Profiles"));
        for tier in TIERS {
            let marker = if *tier == config.tier() { "*" } else { " " };
            let description = profile_description(&paths.repo, tier);
            ui::say(&format!("  {marker} {tier:<10} {description}"));
        }
        ui::info(
            &style,
            "Switch with: dotbat profile <name> [--apply]  (or dotbat install --minimal|--standard|--full)",
        );
        return Ok(0);
    };
    if !TIERS.contains(&name.as_str()) {
        return Err(format!("Unknown profile '{name}'. Available: {}", TIERS.join(", ")).into());
    }
    dotbat::config::set_user_setting(&paths.user_config(), &paths.repo, "profile", "tier", &name)?;
    ui::ok(&style, &format!("Profile set to {name}"));
    if apply {
        install::install(InstallOptions {
            tier: Some(name),
            dry_run: false,
            install_homebrew: false,
            yes: false,
            root: None,
        })?;
    } else {
        ui::info(
            &style,
            "Run `dotbat install` to reconcile tools for this profile",
        );
    }
    Ok(0)
}

fn profile_description(repo: &Path, tier: &str) -> String {
    let path = repo.join("config/profiles").join(format!("{tier}.toml"));
    let Ok(text) = fs::read_to_string(&path) else {
        return String::new();
    };
    let Ok(value) = toml::from_str::<toml::Value>(&text) else {
        return String::new();
    };
    value
        .get("description")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn uninstall(dry_run: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let style = Style::detect();
    let actions = install::uninstall(&paths, dry_run)?;
    if actions.is_empty() {
        ui::ok(&style, "Nothing .Bat-managed found; already uninstalled");
        return Ok(0);
    }
    for action in &actions {
        ui::info(&style, action);
    }
    ui::ok(
        &style,
        if dry_run {
            "Uninstall dry run complete"
        } else {
            "Uninstall complete"
        },
    );
    ui::info(
        &style,
        "Kept: Homebrew packages, backups (dotbat backups), and your user config",
    );
    Ok(0)
}

fn banner_command(
    seed: Option<u64>,
    color: Option<String>,
    width: Option<usize>,
    art_only: bool,
    force: bool,
) -> Result<u8, Box<dyn std::error::Error>> {
    use std::io::IsTerminal;

    use dotbat::banner::{self, ColorMode};

    let paths = Paths::resolve();
    // Startup-safe by design: an unreadable/invalid config or a disabled
    // banner prints nothing and succeeds, so shell startup can call this
    // unconditionally. `dotbat doctor` diagnoses config problems.
    let config = match Config::load(LoadOptions::default()) {
        Ok(config) => config,
        Err(_) => return Ok(0),
    };
    if !force && !config.banner_enabled() {
        return Ok(0);
    }
    let mode = match color {
        Some(value) => ColorMode::parse(&value).ok_or_else(|| {
            format!(
                "Unknown colour mode '{value}'. Available: {}",
                ColorMode::names()
            )
        })?,
        None => ColorMode::parse(&config.banner_color()).unwrap_or(ColorMode::Auto),
    };
    let seed = seed
        .or_else(|| {
            std::env::var("DOTBAT_BANNER_SEED")
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
        })
        .filter(|value| *value != 0)
        .or_else(|| {
            let configured = config.banner_seed();
            (configured != 0).then_some(configured)
        })
        .unwrap_or_else(banner::random_seed);
    let width = width.unwrap_or_else(dotbat::system::terminal_width);
    let sections = if art_only || !config.system_info_enabled() {
        Vec::new()
    } else {
        dotbat::system::collect_with_width(&config, &paths.home, Some(width))
    };
    let style =
        if banner::resolve_mode(mode, std::io::stdout().is_terminal()) == banner::Resolved::Mono {
            Style::new(false)
        } else {
            Style::detect()
        };
    let rendered = banner::render(&sections, &config.theme(), seed, mode, width, &style);
    if !rendered.is_empty() {
        ui::say(&rendered);
    }
    Ok(0)
}

fn system_command(json_out: bool) -> Result<u8, Box<dyn std::error::Error>> {
    let paths = Paths::resolve();
    let config = load_config()?;
    let sections = dotbat::system::collect(&config, &paths.home);
    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&dotbat::system::to_json(&sections))?
        );
    } else {
        let style = Style::detect();
        for line in dotbat::system::render_lines(&sections, &style) {
            ui::say(&line);
        }
    }
    Ok(0)
}

fn completions_command(shell: &str) -> Result<u8, Box<dyn std::error::Error>> {
    use clap::CommandFactory;
    use clap_complete::{generate, Shell};

    let shell = match shell {
        "zsh" => Shell::Zsh,
        "bash" => Shell::Bash,
        "fish" => Shell::Fish,
        other => return Err(format!("Unsupported shell '{other}'. Use: zsh, bash, fish").into()),
    };
    generate(shell, &mut Cli::command(), "dotbat", &mut std::io::stdout());
    Ok(0)
}

#[allow(dead_code)]
fn ensure_dir(path: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(path)
}

#[allow(dead_code)]
fn state_file(paths: &Paths) -> std::path::PathBuf {
    paths.state_file.clone()
}

#[allow(dead_code)]
fn read_json(path: &std::path::Path) -> Option<serde_json::Value> {
    state::read_json(path)
}
