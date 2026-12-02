#!/bin/sh
# Orrery bootstrap installer.
# Usage: curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/orrery/main/bootstrap.sh | bash
set -eu
REPO_URL="${ORRERY_REPO:-https://github.com/ghostfacethegreat/orrery.git}"
INSTALL_DIR="${ORRERY_HOME:-$HOME/.local/share/orrery}"
BRANCH="${ORRERY_BRANCH:-main}"
log() { printf '%s\n' "orrery: $*"; }
err() { printf '%s\n' "orrery: error: $*" >&2; }
need_cmd() { command -v "$1" >/dev/null 2>&1 || { err "missing required command: $1"; exit 1; }; }
need_cmd git
need_cmd python3
if [ -e "$INSTALL_DIR" ]; then
  if ! git -C "$INSTALL_DIR" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    err "$INSTALL_DIR already exists but is not a Git checkout; move it or set ORRERY_HOME to another directory"
    exit 1
  fi
  STATUS=$(git -C "$INSTALL_DIR" status --porcelain --untracked-files=normal)
  if [ -n "$STATUS" ]; then
    err "the existing checkout has local changes; commit or stash them before updating"
    err "Orrery will not reset, overwrite, or discard local work"
    exit 1
  fi
  CURRENT_BRANCH=$(git -C "$INSTALL_DIR" branch --show-current)
  if [ "$CURRENT_BRANCH" != "$BRANCH" ]; then
    err "the existing checkout is on '$CURRENT_BRANCH', expected '$BRANCH'; switch branches manually or set ORRERY_BRANCH"
    exit 1
  fi
  log "updating clean checkout at $INSTALL_DIR"
  if [ "$(git -C "$INSTALL_DIR" rev-parse --is-shallow-repository)" = "true" ]; then
    git -C "$INSTALL_DIR" fetch --unshallow origin "$BRANCH"
  else
    git -C "$INSTALL_DIR" fetch origin "$BRANCH"
  fi
  if ! git -C "$INSTALL_DIR" merge --ff-only FETCH_HEAD; then
    err "could not fast-forward the checkout; inspect its Git history before retrying"
    exit 1
  fi
else
  log "cloning $REPO_URL into $INSTALL_DIR"
  mkdir -p "$(dirname "$INSTALL_DIR")"
  git clone --depth=1 --branch "$BRANCH" "$REPO_URL" "$INSTALL_DIR"
fi
exec "$INSTALL_DIR/install.sh" "$@"
