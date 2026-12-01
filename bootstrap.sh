#!/bin/sh
# Orrery bootstrap installer.
# Usage: curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/orrery/main/bootstrap.sh | bash
set -eu

REPO_URL="${ORRERY_REPO:-https://github.com/ghostfacethegreat/orrery.git}"
INSTALL_DIR="${ORRERY_HOME:-$HOME/.local/share/orrery}"
BRANCH="${ORRERY_BRANCH:-main}"

log() { printf '%s\n' "orrery: $*"; }
err() { printf '%s\n' "orrery: error: $*" >&2; }

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || { err "missing required command: $1"; exit 1; }
}

need_cmd git
need_cmd python3

if [ -d "$INSTALL_DIR/.git" ]; then
  log "updating existing checkout at $INSTALL_DIR"
  git -C "$INSTALL_DIR" fetch --depth=1 origin "$BRANCH"
  git -C "$INSTALL_DIR" checkout "$BRANCH"
  git -C "$INSTALL_DIR" reset --hard "origin/$BRANCH"
else
  log "cloning $REPO_URL into $INSTALL_DIR"
  mkdir -p "$(dirname "$INSTALL_DIR")"
  git clone --depth=1 --branch "$BRANCH" "$REPO_URL" "$INSTALL_DIR"
fi

exec "$INSTALL_DIR/install.sh" "$@"
