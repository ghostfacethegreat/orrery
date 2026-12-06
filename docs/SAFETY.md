# Safety model

.Bat is designed for a personal machine with existing work on it.

## What is never changed automatically

- Existing .Bat checkouts with local or untracked changes; the bootstrap updater refuses to update a dirty tree.
- Existing checkouts on a different branch than the requested update branch.

- Git identity in `~/.gitconfig`
- Cursor settings in `~/.cursor`
- OpenCode config in `~/.config/opencode`
- Login shell (`chsh` is never called)
- System files (no `sudo` in .Bat code)
- Homebrew packages already installed
- PyTorch, model weights, Docker images or other large downloads
- Files you edit after an .Bat backup

## What is managed

A small, explicit list of dotfiles is symlinked into the checkout. New installations use `~/.config/dotbat` and `~/.local/state/dotbat`; existing installations keep the historical `~/.config/orrery` and `~/.local/state/orrery` data directories when present so a product rename does not strand user settings or backups. Before replacing anything, the existing path is moved into `<state-dir>/backups/<timestamp>/`. `~/.zshrc` is copied to the backup before the managed block is appended or refreshed; all content outside the markers is retained byte-for-byte.

## Restore semantics

`dotbat restore <id>` iterates backup entries in reverse:

1. If the destination is an .Bat-owned symlink, remove it.
2. If the destination contains real content or a foreign symlink, keep it and report that fact.
3. Otherwise, move the backed-up item back.

This is deliberately conservative: a restore can be repeated and never clobbers newer user work.

## Manual installation

Applications marked `manual` (currently Icey) are detected, never installed. .Bat prints their documented source so you can decide.

## Bootstrap update safety

The one-command bootstrap checks the existing checkout before updating it. It refuses to proceed when the worktree has staged, unstaged, or untracked changes, and it only advances the requested branch with a fast-forward merge. It never runs `git reset --hard`, deletes local files, or silently switches branches. Commit or stash local changes before updating.

## Homebrew bootstrap

Homebrew installation is opt-in via `--install-homebrew`, confirms on the controlling terminal unless `--yes` is given, and executes the official installer without .Bat-injected `sudo`. If you do not want that, install Homebrew yourself from https://brew.sh and rerun.
