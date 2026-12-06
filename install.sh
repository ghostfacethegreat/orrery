#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT="${DOTBAT_ROOT:-${ORRERY_ROOT:-$SCRIPT_DIR}}"
export DOTBAT_ROOT="$ROOT"
export ORRERY_ROOT="$ROOT"

# Prefer the native Rust CLI. Always run Cargo's incremental build check
# so an existing release binary can never go stale after an update; the
# build is a no-op when sources are unchanged.
if command -v cargo >/dev/null 2>&1; then
  BUILD_LOG=$(mktemp "${TMPDIR:-/tmp}/dotbat-build.XXXXXX")
  if cargo build --release --quiet --manifest-path "$SCRIPT_DIR/Cargo.toml" 2>"$BUILD_LOG"; then
    rm -f "$BUILD_LOG"
    exec "$SCRIPT_DIR/target/release/dotbat" install "$@"
  fi
  printf '%s\n' ".Bat: Rust build failed; falling back to the Python CLI. Build log tail:" >&2
  tail -20 "$BUILD_LOG" >&2
  rm -f "$BUILD_LOG"
fi

export PYTHONPATH="$SCRIPT_DIR/lib${PYTHONPATH:+:$PYTHONPATH}"
exec python3 -m orrery install "$@"
