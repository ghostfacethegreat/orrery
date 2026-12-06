"""Timestamped backups and safe symlink management.

Rules enforced here:

* An existing file, directory or symlink is moved into a timestamped backup
  before .Bat replaces it. Nothing is deleted.
* Restoring never removes a path that the user has since replaced with real
  content; only .Bat-owned symlinks are unlinked.
* Every operation is idempotent and has a dry-run mode.
"""

from __future__ import annotations

import errno
import os
import shutil
import time
from typing import Any, Dict, List, Optional

from .state import Paths
from .util import display_path, ensure_dir, read_json, write_json

MARKER = "dotbat"
LEGACY_MARKER = "orrery"


class BackupSession:
    def __init__(self, paths: Paths, note: str = "install", dry_run: bool = False):
        self.paths = paths
        self.note = note
        self.dry_run = dry_run
        stamp = time.strftime("%Y%m%d-%H%M%S")
        suffix = 0
        base = os.path.join(paths.backups_dir, stamp)
        candidate = base
        while os.path.exists(candidate):
            suffix += 1
            candidate = "{0}-{1}".format(base, suffix)
        self.id = os.path.basename(candidate)
        self.directory = candidate
        self.entries: List[Dict[str, Any]] = []
        self.created = time.strftime("%Y-%m-%dT%H:%M:%S%z")

    @property
    def has_entries(self) -> bool:
        return bool(self.entries)

    def _record(self, entry: Dict[str, Any]) -> None:
        self.entries.append(entry)

    def capture(self, path: str, copy: bool = False) -> Optional[Dict[str, Any]]:
        """Move (or copy) *path* into the backup directory and record it."""
        exists = os.path.lexists(path)
        entry = {
            "path": path,
            "existed": exists,
            "copy": copy,
            "backup": None,
            "symlink": os.path.islink(path),
            "target": os.readlink(path) if os.path.islink(path) else "",
            "kind": _kind(path) if exists else "missing",
        }
        if not exists:
            self._record(entry)
            return entry
        if self.dry_run:
            entry["backup"] = os.path.join(self.directory, _relative_to_home(path))
            self._record(entry)
            return entry

        relative = _relative_to_home(path)
        destination = os.path.join(self.directory, relative)
        ensure_dir(os.path.dirname(destination))
        if copy:
            if os.path.isdir(path) and not os.path.islink(path):
                shutil.copytree(path, destination, symlinks=True)
            else:
                shutil.copy2(path, destination, follow_symlinks=False)
        else:
            try:
                shutil.move(path, destination)
            except OSError as exc:
                if exc.errno != errno.EXDEV:
                    raise
                # Cross-device: copy then remove only after a successful copy.
                if os.path.isdir(path) and not os.path.islink(path):
                    shutil.copytree(path, destination, symlinks=True)
                else:
                    shutil.copy2(path, destination, follow_symlinks=False)
                _remove_path(path)
        entry["backup"] = destination
        self._record(entry)
        return entry

    def finish(self) -> Optional[str]:
        if self.dry_run or not self.entries:
            return None
        manifest = {
            "id": self.id,
            "created": self.created,
            "note": self.note,
            "root": self.paths.repo,
            "entries": self.entries,
        }
        write_json(os.path.join(self.directory, "manifest.json"), manifest)
        return self.directory


def _kind(path: str) -> str:
    if os.path.islink(path):
        return "symlink"
    if os.path.isdir(path):
        return "directory"
    return "file"


def _relative_to_home(path: str) -> str:
    """A backup-internal path that never escapes the backup directory."""
    expanded = os.path.abspath(path)
    relative = expanded.lstrip(os.sep)
    return relative or "root"


def _remove_path(path: str) -> None:
    if os.path.islink(path) or os.path.isfile(path):
        os.unlink(path)
    elif os.path.isdir(path):
        shutil.rmtree(path)


def link_path(
    source: str,
    destination: str,
    session: BackupSession,
    dry_run: bool = False,
) -> str:
    """Symlink *destination* to *source*, backing up anything already there.

    Returns one of: ``linked``, ``unchanged``, ``planned``.
    """
    source = os.path.abspath(source)
    if not os.path.exists(source):
        raise FileNotFoundError(source)
    if os.path.islink(destination) and os.path.realpath(destination) == os.path.realpath(source):
        return "unchanged"
    if dry_run:
        session._record({
            "path": destination,
            "existed": os.path.lexists(destination),
            "copy": False,
            "backup": None,
            "symlink": os.path.islink(destination),
            "target": os.readlink(destination) if os.path.islink(destination) else "",
            "kind": _kind(destination) if os.path.lexists(destination) else "missing",
        })
        return "planned"
    if os.path.lexists(destination):
        session.capture(destination)
    ensure_dir(os.path.dirname(destination))
    os.symlink(source, destination)
    return "linked"


def unlink_owned(destination: str, root: str, dry_run: bool = False) -> bool:
    """Remove a symlink only if it points into the .Bat checkout."""
    if not os.path.islink(destination):
        return False
    target = os.path.realpath(destination)
    root = os.path.realpath(root)
    if not (target == root or target.startswith(root + os.sep)):
        return False
    if not dry_run:
        os.unlink(destination)
    return True


def list_backups(paths: Paths) -> List[Dict[str, Any]]:
    if not os.path.isdir(paths.backups_dir):
        return []
    backups = []
    for name in sorted(os.listdir(paths.backups_dir), reverse=True):
        manifest_path = os.path.join(paths.backups_dir, name, "manifest.json")
        manifest = read_json(manifest_path)
        if manifest:
            backups.append(manifest)
    return backups


def find_backup(paths: Paths, identifier: str) -> Optional[Dict[str, Any]]:
    for manifest in list_backups(paths):
        if manifest.get("id") == identifier:
            return manifest
    return None


def restore(paths: Paths, identifier: str, dry_run: bool = False) -> List[str]:
    """Restore a backup.

    Returns human-readable actions. .Bat-owned symlinks are removed; any
    other path that exists at restore time is preserved and reported instead
    of being overwritten.
    """
    manifest = find_backup(paths, identifier)
    if not manifest:
        raise ValueError("No backup named {0!r}".format(identifier))
    actions: List[str] = []
    for entry in reversed(manifest.get("entries", [])):
        path = entry.get("path", "")
        backup = entry.get("backup")
        if not path:
            continue
        if os.path.lexists(path):
            if os.path.islink(path):
                target = os.path.realpath(path)
                root = os.path.realpath(manifest.get("root") or manifest.get("orrery_root") or paths.repo)
                if target == root or target.startswith(root + os.sep):
                    if not dry_run:
                        os.unlink(path)
                    actions.append("removed .Bat link {0}".format(display_path(path)))
                else:
                    actions.append("kept {0} (it is not a .Bat link)".format(display_path(path)))
                    continue
            else:
                actions.append("kept {0} (real content exists; not overwritten)".format(display_path(path)))
                continue
        if entry.get("existed") and backup and os.path.lexists(backup):
            if not dry_run:
                ensure_dir(os.path.dirname(path))
                shutil.move(backup, path)
            actions.append("restored {0}".format(display_path(path)))
        elif not entry.get("existed"):
            actions.append("left {0} absent".format(display_path(path)))
        else:
            actions.append("backup missing for {0}".format(display_path(path)))
    return actions


def _block_markers():
    return (
        "# >>> dotbat initialize >>>",
        "# <<< dotbat initialize <<<",
    )


def _legacy_block_markers():
    return (
        "# >>> orrery initialize >>>",
        "# <<< orrery initialize <<<",
    )


def managed_block(text: str, path: str) -> str:
    start, end = _block_markers()
    return (
        start + "\n"
        "# Managed by .Bat. Edits inside this block are replaced on install.\n"
        "# Customize the shell in ~/.config/dotbat/ instead.\n"
        + text.strip("\n")
        + "\n"
        + end + "\n"
    )


def _escape_for_double_quotes(value: str) -> str:
    # Backslash, double quote, dollar and backtick would otherwise enable
    # command substitution at shell startup for crafted paths.
    out = []
    for ch in value:
        if ch in '\\"$`':
            out.append("\\")
        out.append(ch)
    return "".join(out)


def _strip_all_blocks(text: str) -> str:
    result = text
    while True:
        stripped = result
        for start, end in (_block_markers(), _legacy_block_markers()):
            if start in stripped and end in stripped:
                before, rest = stripped.split(start, 1)
                _, after = rest.split(end, 1)
                stripped = before + after
        if stripped == result:
            return result
        result = stripped


def apply_shell_block(
    shell_file: str,
    source_file: str,
    session: BackupSession,
    dry_run: bool = False,
) -> str:
    """Append or refresh the managed block in ~/.zshrc."""
    escaped = _escape_for_double_quotes(source_file)
    block = managed_block(
        '[ -f "{0}" ] && source "{0}"'.format(escaped),
        shell_file,
    )
    existing = ""
    if os.path.isfile(shell_file):
        with open(shell_file, "r", encoding="utf-8", errors="replace") as handle:
            existing = handle.read()
    # Replace the current block, or migrate a legacy pre-rebrand block in
    # place so the user's file never ends up with two managed blocks.
    found = None
    for start, end in (_block_markers(), _legacy_block_markers()):
        if start in existing and end in existing:
            found = (start, end)
            break
    if found is not None:
        start, end = found
        before, rest = existing.split(start, 1)
        _, after = rest.split(end, 1)
        # Any additional block of either generation is removed.
        after = _strip_all_blocks(after)
        updated = before + block + after.lstrip("\n")
        if updated == existing:
            return "unchanged"
        if not dry_run:
            session.capture(shell_file, copy=True)
            with open(shell_file, "w", encoding="utf-8") as handle:
                handle.write(updated)
        return "updated"
    prefix = existing
    if prefix and not prefix.endswith("\n"):
        prefix += "\n"
    if prefix:
        prefix += "\n"
    if not dry_run:
        if os.path.exists(shell_file):
            session.capture(shell_file, copy=True)
        ensure_dir(os.path.dirname(shell_file))
        with open(shell_file, "w", encoding="utf-8") as handle:
            handle.write(prefix + block)
    return "appended"


def remove_shell_block(shell_file: str, dry_run: bool = False, session: Optional[BackupSession] = None) -> bool:
    if not os.path.isfile(shell_file):
        return False
    with open(shell_file, "r", encoding="utf-8", errors="replace") as handle:
        text = handle.read()

    def _find(value: str):
        for start, end in (_block_markers(), _legacy_block_markers()):
            if start in value and end in value:
                return start, end
        return None

    if _find(text) is None:
        return False
    if dry_run:
        return True
    # Remove blocks of both generations; capture one copy of the original.
    if session:
        session.capture(shell_file, copy=True)
    updated = text
    while True:
        found = _find(updated)
        if found is None:
            break
        start, end = found
        before, rest = updated.split(start, 1)
        _, after = rest.split(end, 1)
        trimmed = before.rstrip("\n")
        if after.strip("\n"):
            updated = (trimmed + "\n\n" if trimmed else "") + after.lstrip("\n")
        else:
            updated = trimmed + "\n" if trimmed else ""
    with open(shell_file, "w", encoding="utf-8") as handle:
        handle.write(updated)
    return True
