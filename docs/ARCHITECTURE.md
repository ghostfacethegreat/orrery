# Architecture

Orrery separates the shell entry points from all decision logic.

## Entry points

- `bootstrap.sh` — small POSIX script used by the one-command installer. Clones/updates the checkout and delegates.
- `install.sh` — sets `ORRERY_ROOT` and `PYTHONPATH`, then calls `python3 -m orrery install`.
- `uninstall.sh` — removes only managed symlinks and the marked `~/.zshrc` block.
- `bin/orrery` — CLI launcher used by the installed `~/.local/bin/orrery` symlink.

## Python package (`lib/orrery/`)

| Module | Responsibility |
| --- | --- |
| `toml.py` | `tomllib` when available; conservative fallback parser for Python 3.9 |
| `config.py` | defaults + profile + user override layering, validation, app selection |
| `brew.py` | Homebrew discovery and app detection; no shell invocation for package commands |
| `backup.py` | timestamped backups, symlink management, managed zsh block, restore |
| `installer.py` | orchestration: preflight, apps, dotfiles, shell, plugins, CLI, state |
| `doctor.py` | read-only diagnostics |
| `cli.py` | argparse commands and formatting |
| `state.py` | paths and persisted state |
| `util.py` | subprocess/path/color/table helpers |

## Safety boundaries

- `config.py` validates all user input before any action.
- `installer.py` never deletes user content; `backup.py` moves replaced paths into a timestamped directory.
- The only write to `~/.zshrc` is inside `# >>> orrery initialize >>>` markers.
- Package installation is delegated to Homebrew or npm with explicit commands; no `sudo` and no arbitrary shell string from config.
- `restore()` refuses to overwrite real content or foreign symlinks.

## Testing

`tests/test_orrrery.py` uses temporary `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `ORRERY_BIN_DIR` and `ORRERY_ROOT`. It covers TOML parsing, config layering and validation, backups/symlinks/shell blocks, dry-run, CLI commands and doctor. `scripts/check.sh` adds shell syntax, Python compilation, zsh syntax, TOML/YAML parsing and a dry run.
