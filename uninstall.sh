#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT="${DOTBAT_ROOT:-${ORRERY_ROOT:-$SCRIPT_DIR}}"
export DOTBAT_ROOT="$ROOT"
export ORRERY_ROOT="$ROOT"

# Prefer the native Rust uninstaller when a release build is available.
if [ -x "$SCRIPT_DIR/target/release/dotbat" ]; then
  exec "$SCRIPT_DIR/target/release/dotbat" uninstall "$@"
fi

DRY_RUN=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --help|-h)
      cat <<'EOF'
Usage: ./uninstall.sh [--dry-run]

Removes .Bat-managed shell integration and symlinks that point into this
checkout. It does not uninstall Homebrew packages, delete backups, or remove
your personal user config (~/.config/dotbat/dotbat.toml, or the legacy
~/.config/orrery/orrery.toml).
EOF
      exit 0
      ;;
  esac
done

DOTBAT_ROOT="$ROOT" DRY_RUN="$DRY_RUN" python3 - <<'PY'
import os
import shutil
import time

dry_run = os.environ["DRY_RUN"] == "1"
root = os.environ["DOTBAT_ROOT"]
home = os.path.expanduser("~")
# Remove current and legacy (pre-rebrand) managed blocks.
for block_start, block_end in (
    ("# >>> dotbat initialize >>>", "# <<< dotbat initialize <<<"),
    ("# >>> orrery initialize >>>", "# <<< orrery initialize <<<"),
):
    zshrc = os.path.join(home, ".zshrc")
    if not os.path.isfile(zshrc):
        break
    text = open(zshrc, "r", encoding="utf-8", errors="replace").read()
    if block_start in text and block_end in text:
        before, rest = text.split(block_start, 1)
        _, after = rest.split(block_end, 1)
        updated = before.rstrip("\n")
        if after.strip("\n"):
            updated = (updated + "\n\n" if updated else "") + after.lstrip("\n")
        elif updated:
            updated += "\n"
        if dry_run:
            print("would remove managed block from ~/.zshrc")
        else:
            # Back up ~/.zshrc before truncating it, then write atomically.
            stamp = time.strftime("%Y%m%d-%H%M%S")
            backup_dir = os.path.join(
                home, ".local", "state", "dotbat", "backups", "uninstall-sh-" + stamp
            )
            os.makedirs(backup_dir, exist_ok=True)
            shutil.copy2(zshrc, os.path.join(backup_dir, ".zshrc"))
            tmp = zshrc + ".dotbat-tmp-uninstall"
            with open(tmp, "w", encoding="utf-8") as handle:
                handle.write(updated)
            os.replace(tmp, zshrc)
            print(f"backed up ~/.zshrc to {backup_dir}/.zshrc")
            print("removed managed block from ~/.zshrc")
targets = [
    os.path.join(home, ".local/bin/dotbat"),
    os.path.join(home, ".local/bin/orrery"),
    os.path.join(home, ".config/starship.toml"),
    os.path.join(home, ".tmux.conf"),
    os.path.join(home, ".config/ghostty/config"),
    os.path.join(home, ".config/workmux/config.yaml"),
    os.path.join(home, ".config/atuin/config.toml"),
    os.path.join(home, ".config/sesh/sesh.toml"),
    os.path.join(home, ".config/nvim"),
]
seen = set()
for path in targets:
    if path in seen:
        continue
    seen.add(path)
    if os.path.islink(path):
        # readlink (not realpath) so dangling legacy links are also removed
        # when they pointed into this checkout.
        target = os.readlink(path)
        if not os.path.isabs(target):
            target = os.path.normpath(os.path.join(os.path.dirname(path), target))
        repo = os.path.realpath(root)
        target_real = os.path.realpath(target)
        if target_real == repo or target_real.startswith(repo + os.sep) or target == repo or target.startswith(repo + os.sep):
            if dry_run:
                print(f"would remove {path}")
            else:
                os.unlink(path)
                print(f"removed {path}")
print("uninstall complete")
PY
