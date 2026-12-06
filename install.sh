#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
export DOTBAT_ROOT="${DOTBAT_ROOT:-$SCRIPT_DIR}"
export ORRERY_ROOT="${ORRERY_ROOT:-$SCRIPT_DIR}"

# Prefer the native Rust CLI: use an existing release build, or build one
# when Cargo is available. The Python implementation remains as a fallback
# for plain source checkouts without a Rust toolchain.
if [ -x "$SCRIPT_DIR/target/release/dotbat" ]; then
  exec "$SCRIPT_DIR/target/release/dotbat" install "$@"
fi
if command -v cargo >/dev/null 2>&1; then
  if cargo build --release --quiet --manifest-path "$SCRIPT_DIR/Cargo.toml" 2>/dev/null; then
    exec "$SCRIPT_DIR/target/release/dotbat" install "$@"
  fi
  printf '%s\n' ".Bat: Rust build failed; falling back to the Python CLI" >&2
fi

export PYTHONPATH="$SCRIPT_DIR/lib${PYTHONPATH:+:$PYTHONPATH}"
exec python3 -m orrery install "$@"
