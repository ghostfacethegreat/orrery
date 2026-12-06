//! Timestamped backups, safe symlink management and the managed shell block.
//!
//! Rules enforced here:
//!
//! * Existing content is moved into a timestamped backup before being
//!   replaced. Nothing is deleted.
//! * Restore never overwrites real user content and only unlinks symlinks
//!   owned by .Bat.
//! * Every operation is idempotent and supports a dry run.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::{self, Paths};
use crate::state;

/// Legacy (pre-rebrand) shell-block markers. Installs written before the
/// .Bat rename use these; they are migrated in place on the next install.
pub const START_MARKER: &str = "# >>> orrery initialize >>>";
pub const END_MARKER: &str = "# <<< orrery initialize <<<";
pub const DOTBAT_START_MARKER: &str = "# >>> dotbat initialize >>>";
pub const DOTBAT_END_MARKER: &str = "# <<< dotbat initialize <<<";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub existed: bool,
    pub copy: bool,
    pub backup: Option<String>,
    #[serde(rename = "symlink")]
    pub is_symlink: bool,
    pub target: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub created: String,
    pub note: String,
    /// Checkout root at backup time. Older manifests called this
    /// `orrery_root`; the alias keeps them readable.
    #[serde(alias = "orrery_root", default)]
    pub root: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug)]
pub struct BackupSession {
    pub paths: Paths,
    pub note: String,
    pub dry_run: bool,
    pub id: String,
    pub directory: PathBuf,
    pub entries: Vec<Entry>,
    pub created: String,
}

impl BackupSession {
    pub fn new(paths: &Paths, note: &str, dry_run: bool) -> Self {
        let stamp = paths::timestamp_compact();
        let mut candidate = paths.backups_dir.join(&stamp);
        let mut suffix = 0;
        while candidate.exists() {
            suffix += 1;
            candidate = paths.backups_dir.join(format!("{stamp}-{suffix}"));
        }
        let id = candidate
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or(stamp);
        Self {
            paths: paths.clone(),
            note: note.to_string(),
            dry_run,
            id,
            directory: candidate,
            entries: Vec::new(),
            created: paths::timestamp_iso(),
        }
    }

    pub fn has_entries(&self) -> bool {
        !self.entries.is_empty()
    }

    pub fn capture(&mut self, path: &Path, copy: bool) -> io::Result<Entry> {
        let metadata = fs::symlink_metadata(path).ok();
        let exists = metadata.is_some();
        let is_symlink = metadata
            .as_ref()
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false);
        let target = if is_symlink {
            fs::read_link(path)?.to_string_lossy().to_string()
        } else {
            String::new()
        };
        let kind = if !exists {
            "missing"
        } else if is_symlink {
            "symlink"
        } else if metadata.as_ref().map(|meta| meta.is_dir()).unwrap_or(false) {
            "directory"
        } else {
            "file"
        };
        let mut entry = Entry {
            path: path.display().to_string(),
            existed: exists,
            copy,
            backup: None,
            is_symlink,
            target,
            kind: kind.to_string(),
        };
        if !exists {
            self.entries.push(entry.clone());
            return Ok(entry);
        }
        let relative = relative_to_root(path);
        let destination = self.directory.join(relative);
        if self.dry_run {
            entry.backup = Some(destination.display().to_string());
            self.entries.push(entry.clone());
            return Ok(entry);
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if copy {
            copy_path(path, &destination, is_symlink)?;
        } else {
            match fs::rename(path, &destination) {
                Ok(()) => {}
                Err(error) if is_cross_device(&error) => {
                    copy_path(path, &destination, is_symlink)?;
                    remove_path(path)?;
                }
                Err(error) => return Err(error),
            }
        }
        entry.backup = Some(destination.display().to_string());
        self.entries.push(entry.clone());
        Ok(entry)
    }

    pub fn finish(&self) -> io::Result<Option<PathBuf>> {
        if self.dry_run || self.entries.is_empty() {
            return Ok(None);
        }
        let manifest = Manifest {
            id: self.id.clone(),
            created: self.created.clone(),
            note: self.note.clone(),
            root: self.paths.repo.display().to_string(),
            entries: self.entries.clone(),
        };
        let value = serde_json::to_value(&manifest)?;
        state::write_json(&self.directory.join("manifest.json"), &value)?;
        Ok(Some(self.directory.clone()))
    }
}

fn relative_to_root(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut result = PathBuf::new();
    for component in absolute.components() {
        if let std::path::Component::Normal(part) = component {
            result.push(part);
        }
    }
    if result.as_os_str().is_empty() {
        PathBuf::from("root")
    } else {
        result
    }
}

fn is_cross_device(error: &io::Error) -> bool {
    #[cfg(unix)]
    {
        error.raw_os_error() == Some(18) // EXDEV
    }
    #[cfg(not(unix))]
    {
        let _ = error;
        false
    }
}

fn copy_path(source: &Path, destination: &Path, symlink: bool) -> io::Result<()> {
    if symlink {
        let target = fs::read_link(source)?;
        create_symlink(&target, destination)
    } else if source.is_dir() {
        fs::create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let child_destination = destination.join(entry.file_name());
            if file_type.is_symlink() {
                let target = fs::read_link(entry.path())?;
                create_symlink(&target, &child_destination)?;
            } else if file_type.is_dir() {
                copy_path(&entry.path(), &child_destination, false)?;
            } else {
                fs::copy(entry.path(), &child_destination)?;
            }
        }
        Ok(())
    } else {
        fs::copy(source, destination).map(|_| ())
    }
}

fn create_symlink(target: &Path, link: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(not(unix))]
    {
        if target.is_dir() {
            std::os::windows::fs::symlink_dir(target, link)
        } else {
            std::os::windows::fs::symlink_file(target, link)
        }
    }
}

fn remove_path(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || metadata.is_file() {
        fs::remove_file(path)
    } else if metadata.is_dir() {
        fs::remove_dir_all(path)
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkResult {
    Linked,
    Unchanged,
    Planned,
}

impl LinkResult {
    pub fn as_str(self) -> &'static str {
        match self {
            LinkResult::Linked => "linked",
            LinkResult::Unchanged => "unchanged",
            LinkResult::Planned => "planned",
        }
    }
}

pub fn link_path(
    source: &Path,
    destination: &Path,
    session: &mut BackupSession,
    dry_run: bool,
) -> io::Result<LinkResult> {
    let source = fs::canonicalize(source)?;
    if let Ok(metadata) = fs::symlink_metadata(destination) {
        if metadata.file_type().is_symlink() {
            if let Ok(existing) = fs::canonicalize(destination) {
                if existing == source {
                    return Ok(LinkResult::Unchanged);
                }
            }
        }
    }
    if dry_run {
        session.capture(destination, false)?;
        return Ok(LinkResult::Planned);
    }
    if fs::symlink_metadata(destination).is_ok() {
        session.capture(destination, false)?;
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    create_symlink(&source, destination)?;
    Ok(LinkResult::Linked)
}

pub fn unlink_owned(destination: &Path, root: &Path, dry_run: bool) -> io::Result<bool> {
    let metadata = match fs::symlink_metadata(destination) {
        Ok(metadata) => metadata,
        Err(_) => return Ok(false),
    };
    if !metadata.file_type().is_symlink() {
        return Ok(false);
    }
    let target = fs::canonicalize(destination)?;
    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    if target != root && !target.starts_with(&root) {
        return Ok(false);
    }
    if !dry_run {
        fs::remove_file(destination)?;
    }
    Ok(true)
}

pub fn list_backups(paths: &Paths) -> Vec<Manifest> {
    let mut result = Vec::new();
    let Ok(entries) = fs::read_dir(&paths.backups_dir) else {
        return result;
    };
    let mut names: Vec<OsString> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
        .collect();
    names.sort();
    names.reverse();
    for name in names {
        let manifest_path = paths.backups_dir.join(&name).join("manifest.json");
        if let Some(value) = state::read_json(&manifest_path) {
            if let Ok(manifest) = serde_json::from_value::<Manifest>(value) {
                result.push(manifest);
            }
        }
    }
    result
}

pub fn find_backup(paths: &Paths, identifier: &str) -> Option<Manifest> {
    list_backups(paths)
        .into_iter()
        .find(|manifest| manifest.id == identifier)
}

pub fn restore(paths: &Paths, identifier: &str, dry_run: bool) -> Result<Vec<String>, String> {
    let manifest =
        find_backup(paths, identifier).ok_or_else(|| format!("No backup named {identifier:?}"))?;
    let mut actions = Vec::new();
    for entry in manifest.entries.iter().rev() {
        let path = PathBuf::from(&entry.path);
        if path.exists() || fs::symlink_metadata(&path).is_ok() {
            let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if metadata.file_type().is_symlink() {
                let target = fs::canonicalize(&path).unwrap_or_default();
                // A manifest with a missing/empty root must never make the
                // ownership check pass vacuously: fall back to this
                // checkout, mirroring the Python implementation.
                let root_value = if manifest.root.is_empty() {
                    paths.repo.display().to_string()
                } else {
                    manifest.root.clone()
                };
                let root =
                    fs::canonicalize(&root_value).unwrap_or_else(|_| PathBuf::from(&root_value));
                if target == root || target.starts_with(&root) {
                    if !dry_run {
                        fs::remove_file(&path).map_err(|error| error.to_string())?;
                    }
                    actions.push(format!("removed .Bat link {}", path.display()));
                } else {
                    actions.push(format!("kept {} (it is not a .Bat link)", path.display()));
                    continue;
                }
            } else {
                actions.push(format!(
                    "kept {} (real content exists; not overwritten)",
                    path.display()
                ));
                continue;
            }
        }
        if entry.existed {
            if let Some(backup) = &entry.backup {
                let backup = PathBuf::from(backup);
                if fs::symlink_metadata(&backup).is_ok() {
                    if !dry_run {
                        if let Some(parent) = path.parent() {
                            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                        }
                        move_path(&backup, &path).map_err(|error| error.to_string())?;
                    }
                    actions.push(format!("restored {}", path.display()));
                } else {
                    actions.push(format!("backup missing for {}", path.display()));
                }
            }
        } else {
            actions.push(format!("left {} absent", path.display()));
        }
    }
    Ok(actions)
}

fn move_path(source: &Path, destination: &Path) -> io::Result<()> {
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(error) if is_cross_device(&error) => {
            let symlink = fs::symlink_metadata(source)?.file_type().is_symlink();
            copy_path(source, destination, symlink)?;
            remove_path(source)
        }
        Err(error) => Err(error),
    }
}

pub fn managed_block(text: &str) -> String {
    format!(
        "{DOTBAT_START_MARKER}\n# Managed by .Bat. Edits inside this block are replaced on install.\n# Customize the shell in ~/.config/dotbat/ instead.\n{}\n{DOTBAT_END_MARKER}\n",
        text.trim_matches('\n')
    )
}

/// Locate a marker pair, returning `(start, index just past the end marker)`.
fn find_block(text: &str, start_marker: &str, end_marker: &str) -> Option<(usize, usize)> {
    let start = text.find(start_marker)?;
    let end = text[start..].find(end_marker)? + start + end_marker.len();
    Some((start, end))
}

/// Escape a path for safe inclusion inside a double-quoted shell string:
/// backslash, double quote, dollar and backtick would otherwise enable
/// command substitution at every shell startup for crafted paths.
fn escape_for_double_quotes(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(ch, '\\' | '"' | '$' | '`') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Remove every managed block (current and legacy markers) from `text`.
fn strip_all_blocks(text: &str) -> String {
    let mut result = text.to_string();
    loop {
        let found = find_block(&result, DOTBAT_START_MARKER, DOTBAT_END_MARKER)
            .or_else(|| find_block(&result, START_MARKER, END_MARKER));
        let Some((start, end)) = found else {
            return result;
        };
        let mut next = result[..start].to_string();
        next.push_str(&result[end..]);
        result = next;
    }
}

pub fn apply_shell_block(
    shell_file: &Path,
    source_file: &Path,
    session: &mut BackupSession,
    dry_run: bool,
) -> io::Result<&'static str> {
    let escaped = escape_for_double_quotes(&source_file.display().to_string());
    let block = managed_block(&format!("[ -f \"{escaped}\" ] && source \"{escaped}\""));
    let existing = fs::read_to_string(shell_file).unwrap_or_default();
    // Replace the current block, or migrate a legacy pre-rebrand block in
    // place so the user's file never ends up with two managed blocks.
    // Any additional block of either generation is removed.
    let found = find_block(&existing, DOTBAT_START_MARKER, DOTBAT_END_MARKER)
        .or_else(|| find_block(&existing, START_MARKER, END_MARKER));
    if let Some((start, end)) = found {
        let before = &existing[..start];
        let after = strip_all_blocks(&existing[end..]);
        let updated = format!("{before}{block}{}", after.trim_start_matches('\n'));
        if updated == existing {
            return Ok("unchanged");
        }
        if !dry_run {
            session.capture(shell_file, true)?;
            state::write_atomic(shell_file, &updated)?;
        }
        return Ok("updated");
    }
    let mut prefix = existing;
    if !prefix.is_empty() && !prefix.ends_with('\n') {
        prefix.push('\n');
    }
    if !prefix.is_empty() {
        prefix.push('\n');
    }
    if !dry_run {
        if shell_file.exists() {
            session.capture(shell_file, true)?;
        }
        state::write_atomic(shell_file, &format!("{prefix}{block}"))?;
    }
    Ok("appended")
}

pub fn remove_shell_block(
    shell_file: &Path,
    dry_run: bool,
    mut session: Option<&mut BackupSession>,
) -> io::Result<bool> {
    let Ok(mut text) = fs::read_to_string(shell_file) else {
        return Ok(false);
    };
    if find_block(&text, DOTBAT_START_MARKER, DOTBAT_END_MARKER).is_none()
        && find_block(&text, START_MARKER, END_MARKER).is_none()
    {
        return Ok(false);
    }
    if dry_run {
        return Ok(true);
    }
    // Remove blocks of both generations (a file may contain both after a
    // partial migration); capture one copy of the original first.
    let mut captured = false;
    while let Some((start, end)) = find_block(&text, DOTBAT_START_MARKER, DOTBAT_END_MARKER)
        .or_else(|| find_block(&text, START_MARKER, END_MARKER))
    {
        if !captured {
            if let Some(session) = session.as_deref_mut() {
                session.capture(shell_file, true)?;
            }
            captured = true;
        }
        let before = text[..start].trim_end_matches('\n');
        let after = &text[end..];
        text = if after.trim_matches('\n').is_empty() {
            if before.is_empty() {
                String::new()
            } else {
                format!("{before}\n")
            }
        } else if before.is_empty() {
            after.trim_start_matches('\n').to_string()
        } else {
            format!("{before}\n\n{}", after.trim_start_matches('\n'))
        };
    }
    state::write_atomic(shell_file, &text)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn temp_paths() -> (tempfile::TempDir, Paths, std::sync::MutexGuard<'static, ()>) {
        let guard = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_STATE_HOME", dir.path().join("state"));
        std::env::set_var("XDG_CONFIG_HOME", dir.path().join("config"));
        let paths = Paths::resolve();
        paths.ensure().unwrap();
        (dir, paths, guard)
    }

    #[test]
    fn capture_link_and_manifest() {
        let (_dir, paths, _guard) = temp_paths();
        let mut session = BackupSession::new(&paths, "test", false);
        let original = paths.home.join(".zshrc");
        fs::write(&original, "export KEEP=1\n").unwrap();
        session.capture(&original, false).unwrap();
        assert!(!original.exists());
        let source = paths.repo.join("dotfiles/starship/starship.toml");
        let destination = paths.home.join(".config/starship.toml");
        assert_eq!(
            link_path(&source, &destination, &mut session, false).unwrap(),
            LinkResult::Linked
        );
        assert_eq!(
            link_path(&source, &destination, &mut session, false).unwrap(),
            LinkResult::Unchanged
        );
        assert!(fs::symlink_metadata(&destination)
            .unwrap()
            .file_type()
            .is_symlink());
        let backup = session.finish().unwrap().unwrap();
        let manifest: Manifest =
            serde_json::from_value(state::read_json(&backup.join("manifest.json")).unwrap())
                .unwrap();
        assert_eq!(manifest.note, "test");
        assert!(manifest
            .entries
            .iter()
            .any(|entry| entry.path == original.display().to_string()));
    }

    #[test]
    fn shell_block_preserves_existing_content() {
        let (_dir, paths, _guard) = temp_paths();
        let mut session = BackupSession::new(&paths, "shell", false);
        let zshrc = paths.home.join(".zshrc");
        fs::write(&zshrc, "export PREEXISTING=yes\n").unwrap();
        let source = paths.repo.join("dotfiles/zsh/dotbat.zsh");
        assert_eq!(
            apply_shell_block(&zshrc, &source, &mut session, false).unwrap(),
            "appended"
        );
        let text = fs::read_to_string(&zshrc).unwrap();
        assert!(text.contains("export PREEXISTING=yes"));
        assert!(text.contains(DOTBAT_START_MARKER));
        assert_eq!(
            apply_shell_block(&zshrc, &source, &mut session, false).unwrap(),
            "unchanged"
        );
        assert!(remove_shell_block(&zshrc, false, Some(&mut session)).unwrap());
        let text = fs::read_to_string(&zshrc).unwrap();
        assert!(text.contains("export PREEXISTING=yes"));
        assert!(!text.contains(DOTBAT_START_MARKER));
    }

    #[test]
    fn legacy_shell_block_is_migrated_in_place() {
        let (_dir, paths, _guard) = temp_paths();
        let mut session = BackupSession::new(&paths, "migrate", false);
        let zshrc = paths.home.join(".zshrc");
        std::fs::write(&zshrc, "export BEFORE=1\n").unwrap();
        let source = paths.repo.join("dotfiles/zsh/dotbat.zsh");
        apply_shell_block(&zshrc, &source, &mut session, false).unwrap();
        // Rewrite the block with legacy markers, as an old install left it.
        let text = std::fs::read_to_string(&zshrc)
            .unwrap()
            .replace(DOTBAT_START_MARKER, START_MARKER);
        let text = text.replace(DOTBAT_END_MARKER, END_MARKER);
        std::fs::write(&zshrc, &text).unwrap();
        assert_eq!(
            apply_shell_block(&zshrc, &source, &mut session, false).unwrap(),
            "updated"
        );
        let migrated = std::fs::read_to_string(&zshrc).unwrap();
        assert!(migrated.contains("export BEFORE=1"));
        assert!(migrated.contains(DOTBAT_START_MARKER));
        assert!(!migrated.contains(START_MARKER));
        // Legacy blocks are also removable.
        let legacy = migrated
            .replace(DOTBAT_START_MARKER, START_MARKER)
            .replace(DOTBAT_END_MARKER, END_MARKER);
        std::fs::write(&zshrc, &legacy).unwrap();
        assert!(remove_shell_block(&zshrc, false, Some(&mut session)).unwrap());
        assert!(!std::fs::read_to_string(&zshrc)
            .unwrap()
            .contains("initialize"));
    }

    #[test]
    fn legacy_manifest_with_orrery_root_parses() {
        // Manifests written before the .Bat rename use `orrery_root`.
        let value: serde_json::Value = serde_json::json!({
            "id": "20260101-000000",
            "created": "2026-01-01T00:00:00+0000",
            "note": "install",
            "orrery_root": "/some/checkout",
            "entries": []
        });
        let manifest: Manifest = serde_json::from_value(value).unwrap();
        assert_eq!(manifest.root, "/some/checkout");
        // New manifests write the neutral field name.
        let written = serde_json::to_value(&manifest).unwrap();
        assert_eq!(written["root"], "/some/checkout");
        assert!(written.get("orrery_root").is_none());
    }

    #[test]
    fn shell_block_path_is_escaped_for_double_quotes() {
        let (_dir, paths, _guard) = temp_paths();
        let mut session = BackupSession::new(&paths, "escape", false);
        let zshrc = paths.home.join(".zshrc");
        std::fs::write(&zshrc, "export SAFE=yes\n").unwrap();
        let hostile = Path::new("/tmp/$(touch /tmp/pwned)\"`id`/dotbat.zsh");
        apply_shell_block(&zshrc, hostile, &mut session, false).unwrap();
        let text = std::fs::read_to_string(&zshrc).unwrap();
        assert!(text.contains("\\$("), "dollar not escaped: {text}");
        assert!(text.contains("\\\""), "quote not escaped: {text}");
        assert!(text.contains("\\`"), "backtick not escaped: {text}");
        assert!(
            !text.contains("\"/tmp/$("),
            "unescaped substitution survived: {text}"
        );
    }

    #[test]
    fn both_block_generations_are_removed_together() {
        let (_dir, paths, _guard) = temp_paths();
        let mut session = BackupSession::new(&paths, "both", false);
        let zshrc = paths.home.join(".zshrc");
        std::fs::write(
            &zshrc,
            format!(
                "export KEEP=1\n{DOTBAT_START_MARKER}\nnew\n{DOTBAT_END_MARKER}\n{START_MARKER}\nold\n{END_MARKER}\nexport AFTER=2\n"
            ),
        )
        .unwrap();
        // Re-applying migrates to exactly one (current) block.
        let source = paths.repo.join("dotfiles/zsh/dotbat.zsh");
        apply_shell_block(&zshrc, &source, &mut session, false).unwrap();
        let text = std::fs::read_to_string(&zshrc).unwrap();
        assert_eq!(text.matches("initialize >>>").count(), 1, "{text}");
        assert!(text.contains(DOTBAT_START_MARKER), "{text}");
        assert!(text.contains("export KEEP=1"));
        assert!(text.contains("export AFTER=2"));
        // Removal clears both generations.
        std::fs::write(
            &zshrc,
            format!(
                "export KEEP=1\n{DOTBAT_START_MARKER}\nnew\n{DOTBAT_END_MARKER}\n{START_MARKER}\nold\n{END_MARKER}\n"
            ),
        )
        .unwrap();
        assert!(remove_shell_block(&zshrc, false, Some(&mut session)).unwrap());
        let text = std::fs::read_to_string(&zshrc).unwrap();
        assert!(!text.contains("initialize"), "{text}");
        assert!(text.contains("export KEEP=1"));
    }

    #[test]
    fn dry_run_changes_nothing() {
        let (_dir, paths, _guard) = temp_paths();
        let mut session = BackupSession::new(&paths, "dry", true);
        let existing = paths.home.join(".tmux.conf");
        fs::write(&existing, "old\n").unwrap();
        let source = paths.repo.join("dotfiles/tmux/tmux.conf");
        assert_eq!(
            link_path(&source, &existing, &mut session, true).unwrap(),
            LinkResult::Planned
        );
        assert_eq!(fs::read_to_string(&existing).unwrap(), "old\n");
        assert!(session.finish().unwrap().is_none());
    }
}
