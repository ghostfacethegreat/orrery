#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
export ORRERY_ROOT="${ORRERY_ROOT:-$SCRIPT_DIR}"
export PYTHONPATH="$ORRERY_ROOT/lib${PYTHONPATH:+:$PYTHONPATH}"

exec python3 -m orrery install "$@"
