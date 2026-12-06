#!/bin/sh
set -eu
ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"
export PYTHONPATH="$ROOT/lib${PYTHONPATH:+:$PYTHONPATH}"

echo "==> shell syntax"
for script in bootstrap.sh install.sh uninstall.sh scripts/*.sh; do
  sh -n "$script"
  echo "ok: $script"
done

if command -v cargo >/dev/null 2>&1; then
  echo "==> cargo fmt"
  cargo fmt --all -- --check
  echo "ok: cargo fmt"

  echo "==> cargo clippy"
  cargo clippy --all-targets -- -D warnings
  echo "ok: cargo clippy"

  echo "==> cargo test"
  cargo test
  echo "ok: cargo test"

  echo "==> native dry run"
  DOTBAT_ROOT=$ROOT ORRERY_ROOT=$ROOT cargo run --quiet --bin dotbat -- install --dry-run --minimal >/dev/null
  echo "ok: native dry run"
else
  echo "==> Rust checks skipped (cargo unavailable)"
fi

echo "==> Python compile"
python3 -m compileall -q lib bin tests

echo "==> unit tests"
python3 -m unittest discover -s tests -v

echo "==> zsh syntax"
if command -v zsh >/dev/null 2>&1; then
  zsh -n dotfiles/zsh/dotbat.zsh
  echo "ok: dotfiles/zsh/dotbat.zsh"
else
  echo "skip: zsh unavailable"
fi

echo "==> TOML parse"
python3 - <<'PY'
from pathlib import Path
from orrery import toml
for path in sorted(Path('.').glob('config/**/*.toml')) + sorted(Path('.').glob('dotfiles/**/*.toml')):
    toml.loads(path.read_text())
    print('ok:', path)
PY

echo "==> YAML parse"
python3 - <<'PY'
from pathlib import Path
try:
    import yaml
except ImportError:
    print('skip: PyYAML unavailable')
else:
    for path in sorted(Path('.').glob('**/*.y*ml')):
        if '.git' in path.parts:
            continue
        yaml.safe_load(path.read_text())
        print('ok:', path)
PY

echo "==> dry run"
DOTBAT_ROOT=$ROOT ORRERY_ROOT=$ROOT python3 -m orrery install --dry-run --minimal >/dev/null
echo "ok: dry run"

echo "all checks passed"
