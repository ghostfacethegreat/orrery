# Safety model

Orrery is designed for a personal machine with existing work on it.

## What is never changed automatically

- Git identity in `~/.gitconfig`
- Cursor settings in `~/.cursor`
- OpenCode config in `~/.config/opencode`
- Login shell (`chsh` is never called)
- System files (no `sudo` in Orrery code)
- Homebrew packages already installed
- PyTorch, model weights, Docker images or other large downloads
- Files you edit after an Orrery backup

## What is managed

A small, explicit list of dotfiles is symlinked into the checkout. Before replacing anything, the existing path is moved into `~/.local/state/orrery/backups/<timestamp>/`. `~/.zshrc` is copied to the backup before the managed block is appended or refreshed; all content outside the markers is retained byte-for-byte.

## Restore semantics

`orrery restore <id>` iterates backup entries in reverse:

1. If the destination is an Orrery-owned symlink, remove it.
2. If the destination contains real content or a foreign symlink, keep it and report that fact.
3. Otherwise, move the backed-up item back.

This is deliberately conservative: a restore can be repeated and never clobbers newer user work.

## Manual installation

Applications marked `manual` (currently Icey) are detected, never installed. Orrery prints their documented source so you can decide.

## Homebrew bootstrap

Homebrew installation is opt-in via `--install-homebrew`, confirms on the controlling terminal unless `--yes` is given, and executes the official installer without Orrery-injected `sudo`. If you do not want that, install Homebrew yourself from https://brew.sh and rerun.
