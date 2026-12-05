#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
export ORRERY_ROOT="${ORRERY_ROOT:-$SCRIPT_DIR}"
export PYTHONPATH="$ORRERY_ROOT/lib${PYTHONPATH:+:$PYTHONPATH}"

DRY_RUN=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --help|-h)
      cat <<'EOF'
Usage: ./uninstall.sh [--dry-run]

Removes .Bat-managed shell integration and symlinks that point into this
checkout. It does not uninstall Homebrew packages, delete backups, or remove
your personal ~/.config/orrery/orrery.toml.
EOF
      exit 0
      ;;
  esac
done

python3 - "$DRY_RUN" <<'PY'
import os, sys
dry_run = sys.argv[1] == '1'
root = os.environ['ORRERY_ROOT']
home = os.path.expanduser('~')
block_start = '# >>> orrery initialize >>>'
block_end = '# <<< orrery initialize <<<'
zshrc = os.path.join(home, '.zshrc')
if os.path.isfile(zshrc):
    text = open(zshrc, 'r', encoding='utf-8', errors='replace').read()
    if block_start in text and block_end in text:
        before, rest = text.split(block_start, 1)
        _, after = rest.split(block_end, 1)
        updated = before.rstrip('\n')
        if after.strip('\n'):
            updated = (updated + '\n\n' if updated else '') + after.lstrip('\n')
        elif updated:
            updated += '\n'
        if dry_run:
            print('would remove managed block from ~/.zshrc')
        else:
            open(zshrc, 'w', encoding='utf-8').write(updated)
            print('removed managed block from ~/.zshrc')
targets = [
    os.path.join(home, '.local/bin/dotbat'),
    os.path.join(home, '.local/bin/orrery'),
    os.path.join(home, '.config/starship.toml'),
    os.path.join(home, '.tmux.conf'),
    os.path.join(home, '.config/ghostty/config'),
    os.path.join(home, '.config/workmux/config.yaml'),
    os.path.join(home, '.config/atuin/config.toml'),
    os.path.join(home, '.config/sesh/sesh.toml'),
    os.path.join(home, '.config/nvim'),
]
for path in targets:
    if os.path.islink(path):
        target = os.path.realpath(path)
        repo = os.path.realpath(root)
        if target == repo or target.startswith(repo + os.sep):
            if dry_run:
                print(f'would remove {path}')
            else:
                os.unlink(path)
                print(f'removed {path}')
print('uninstall complete')
PY
