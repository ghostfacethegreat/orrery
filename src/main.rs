//! `dotbat` command-line entry point.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use serde_json::json;

use dotbat::backup;
use dotbat::brew::{self, Brew};
use dotbat::config::{Config, LoadOptions};
use dotbat::install::{self, InstallOptions};
use dotbat::paths::Paths;
use dotbat::projects;
use dotbat::state;
use dotbat::ui::{self, Style};
use dotbat::{PRODUCT, TAGLINE, VERSION};

#[derive(Debug, Parser)]
#[command(name = "dotbat", version = VERSION, about = ".Bat — personal macOS workstation")]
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
    /// Interactive first-run setup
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
    /// List applications and status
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
        ("dotbat apps", "Show application status"),
        ("dotbat projects", "List configured projects"),
        ("dotbat open <name>", "Open a project in your editor"),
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
    }
    install::install(InstallOptions {
        dry_run,
        ..Default::default()
    })?;
    Ok(0)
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
