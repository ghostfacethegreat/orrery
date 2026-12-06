//! Project discovery, creation and opening.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn discover(projects: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    for base in projects {
        let Ok(entries) = fs::read_dir(base) else {
            continue;
        };
        let mut names: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .filter(|path| {
                !path
                    .file_name()
                    .map(|name| name.to_string_lossy().starts_with('.'))
                    .unwrap_or(false)
            })
            .collect();
        names.sort();
        for path in names {
            let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen.insert(real) {
                found.push(path);
            }
        }
    }
    found
}

pub fn create(name: &str, base: Option<&Path>, projects: &[PathBuf]) -> Result<PathBuf, String> {
    let base = base
        .map(|path| crate::paths::expand(&path.display().to_string()))
        .or_else(|| projects.first().cloned())
        .unwrap_or_else(|| crate::paths::home_dir().join("Projects"));
    let path = base.join(name);
    if path.exists() {
        return Ok(path);
    }
    fs::create_dir_all(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

pub fn open(
    target: &str,
    editor_override: Option<&str>,
    visual_editor: &str,
    projects: &[PathBuf],
) -> Result<(), String> {
    let expanded = crate::paths::expand(target);
    let candidate = if expanded.exists() {
        expanded
    } else {
        let mut matches = Vec::new();
        for base in projects {
            let path = base.join(target);
            if path.exists() {
                matches.push(path);
            }
        }
        matches
            .into_iter()
            .next()
            .ok_or_else(|| format!("No project found: {target}"))?
    };

    let editor = editor_override
        .map(str::to_string)
        .or_else(|| {
            if visual_editor.is_empty() {
                None
            } else {
                Some(visual_editor.to_string())
            }
        })
        .or_else(|| std::env::var("VISUAL").ok())
        .or_else(|| std::env::var("EDITOR").ok())
        .unwrap_or_else(|| "open".to_string());

    if crate::brew::which(&editor).is_some() {
        let mut command = Command::new(&editor);
        command.arg(&candidate);
        exec_command(&mut command, &editor)?;
    }
    exec_command(Command::new("open").arg(&candidate), "open")
}

fn exec_command(command: &mut Command, name: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = command.exec();
        Err(format!("could not run {name}: {error}"))
    }
    #[cfg(not(unix))]
    {
        let status = command
            .status()
            .map_err(|error| format!("could not run {name}: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{name} exited with {status}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discover_skips_hidden_and_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("alpha")).unwrap();
        fs::create_dir(dir.path().join(".hidden")).unwrap();
        fs::write(dir.path().join("file.txt"), "").unwrap();
        let found = discover(&[dir.path().to_path_buf()]);
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with("alpha"));
    }

    #[test]
    fn create_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = create("demo", Some(dir.path()), &[]).unwrap();
        assert!(path.is_dir());
        let again = create("demo", Some(dir.path()), &[]).unwrap();
        assert_eq!(path, again);
    }
}
