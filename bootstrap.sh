#!/bin/sh
# .Bat bootstrap installer.
# Usage: curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/orrery/main/bootstrap.sh | bash
set -eu

REPO_URL="${DOTBAT_REPO:-${ORRERY_REPO:-https://github.com/ghostfacethegreat/orrery.git}}"
INSTALL_DIR="${DOTBAT_HOME:-${ORRERY_HOME:-$HOME/.local/share/dotbat}}"
BRANCH="${DOTBAT_BRANCH:-${ORRERY_BRANCH:-main}}"

# Reuse an existing Orrery checkout instead of making a duplicate installation.
if [ ! -e "$INSTALL_DIR" ] && [ -d "$HOME/.local/share/orrery/.git" ]; then
  INSTALL_DIR="$HOME/.local/share/orrery"
fi

log() { printf '%s\n' ".Bat: $*"; }
err() { printf '%s\n' ".Bat: error: $*" >&2; }
need_cmd() { command -v "$1" >/dev/null 2>&1 || { err "missing required command: $1"; exit 1; }; }

need_cmd git
# python3 is only required for the fallback CLI; install.sh prefers the
# native Rust build when Cargo is available. Fail early if neither exists.
if ! command -v cargo >/dev/null 2>&1 && ! command -v python3 >/dev/null 2>&1; then
  err "neither cargo (Rust) nor python3 was found; .Bat needs one of them to install"
  exit 1
fi

if [ -e "$INSTALL_DIR" ]; then
  if ! git -C "$INSTALL_DIR" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    err "$INSTALL_DIR already exists but is not a Git checkout; move it or set DOTBAT_HOME to another directory"
    exit 1
  fi
  STATUS=$(git -C "$INSTALL_DIR" status --porcelain --untracked-files=normal)
  if [ -n "$STATUS" ]; then
    err "the existing checkout has local changes; commit or stash them before updating"
    err ".Bat will not reset, overwrite, or discard local work"
    exit 1
  fi
  CURRENT_BRANCH=$(git -C "$INSTALL_DIR" branch --show-current)
  if [ "$CURRENT_BRANCH" != "$BRANCH" ]; then
    err "the existing checkout is on '$CURRENT_BRANCH', expected '$BRANCH'; switch branches manually or set DOTBAT_BRANCH"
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
