<p align="center">
  <img src="assets/orrery-wordmark.svg" alt="Orrery" width="720">
</p>

<p align="center">
  <a href="https://github.com/ghostfacethegreat/orrery/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ghostfacethegreat/orrery/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Platform: macOS" src="https://img.shields.io/badge/platform-macOS-8b7cf6?style=flat-square">
  <img alt="Requires: Python 3" src="https://img.shields.io/badge/Python-3.9%2B-c4b5fd?style=flat-square">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-86efac?style=flat-square">
</p>

A reproducible, personal macOS development workstation. One command installs a fast zsh/Starship/tmux/Neovim environment, detects applications you already have, respects your existing dotfiles, and keeps every change reversible.

> **Your tools. Your workflow. Your universe.**

## Contents

- [Why Orrery](#why-orrery)
- [Install](#install)
- [Install modes](#install-modes)
- [What it installs](#what-it-installs)
- [Commands](#commands)
- [Configuration](#configuration)
- [Miyori AI workstation](#miyori-ai-workstation)
- [Safety and backups](#safety-and-backups)
- [Terminal demonstrations](#terminal-demonstrations)
- [Troubleshooting](#troubleshooting)
- [Update and uninstall](#update-and-uninstall)
- [Compatibility](#compatibility)
- [Repository structure](#repository-structure)
- [Development](#development)
- [Community and independent work](#community-and-independent-work)
- [Roadmap](docs/ROADMAP.md)
- [Security](SECURITY.md)
- [License](#license)

## Why Orrery

- **Terminal-first:** tuned zsh, Starship, Atuin, fzf, zoxide, autosuggestions, syntax highlighting, tmux, Neovim and modern file/search tools.
- **Agent-ready:** OpenCode is the primary terminal agent; Workmux and Worktrunk are configured around it.
- **Personal but portable:** violet/graphite/lavender/silver branding, one TOML config, no hardcoded username.
- **Non-destructive:** existing files are backed up with timestamps; symlinks are adopted safely; nothing is deleted without your approval.
- **Idempotent:** repeated runs converge on the same state.
- **No surprises:** no `chsh`, no indiscriminate `sudo`, no PyTorch/model downloads, no Docker by default, no automatic shell profile rewrite outside a clearly marked block.

<details>
<summary><strong>Design principles</strong></summary>

1. Detect before installing. A non-Homebrew Cursor or OpenCode install is recognised and left alone.
2. Manage only a small set of dotfiles through explicit symlinks.
3. Put shell changes inside a marked block in `~/.zshrc`; everything outside it stays yours.
4. Keep the installer dependency-free (Python standard library only).
5. Make dry-run, backup and restore first-class operations.

</details>

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/orrery/main/bootstrap.sh | bash
```

The bootstrap clones Orrery to `~/.local/share/orrery` and runs `install.sh`. Set `ORRERY_HOME` to change that location.

From an existing checkout:

```sh
./install.sh                 # standard profile (safe defaults)
./install.sh --minimal       # terminal essentials only
./install.sh --full          # everything, including optional agents/Lua tools
./install.sh --dry-run       # show planned actions; change nothing
./install.sh --help
```

Homebrew is required for package installation. If it is missing, Orrery prints the official install instructions. You may explicitly opt in with `--install-homebrew` after reviewing [brew.sh](https://brew.sh).

## Install modes

| Mode | What you get | GUI apps | Agents | Best for |
| --- | --- | --- | --- | --- |
| `--minimal` | zsh, Starship, autosuggestions, syntax highlighting, tmux, Neovim, mise, uv, zoxide, fzf, ripgrep, fd, bat, eza, jq, Python, Node | none | none installed automatically | lean terminal foundation |
| `--standard` | minimal + Atuin, sesh, Superfile, Television, Workmux, Worktrunk, lazygit, git-delta, pnpm, Rustup, Rojo, Ghostty, Cursor, Nerd Font | Ghostty, Cursor | OpenCode | daily workstation and Miyori development |
| `--full` | standard + Herdr, TUIOS, Pi, Go, Lua, Luau | same as standard | OpenCode + Pi | exploring the full terminal ecosystem |

Tiers are cumulative. Optional desktop apps (Wallspace, Thock, Vorssaint, Icey) are detected but never installed unless enabled in your config.

<details>
<summary><strong>Package manager notes</strong></summary>

- Formulae and casks are installed with Homebrew. Existing casks/apps are detected before any `brew install`.
- Pi is installed through npm with `--ignore-scripts`, not through an unreviewed `curl | sh`.
- Icey is not a Homebrew cask; Orrery detects `/Applications/Icey.app` and links to its manual source.
- tmux plugins use TPM. After install, press `Ctrl-a` then `I` inside tmux to fetch them.

</details>

## What it installs

Orrery manages these dotfiles through symlinks, backing up anything already present:

| Path | Source |
| --- | --- |
| `~/.config/starship.toml` | `dotfiles/starship/starship.toml` |
| `~/.tmux.conf` | `dotfiles/tmux/tmux.conf` |
| `~/.config/ghostty/config` | `dotfiles/ghostty/config` |
| `~/.config/workmux/config.yaml` | `dotfiles/workmux/config.yaml` |
| `~/.config/atuin/config.toml` | `dotfiles/atuin/config.toml` |
| `~/.config/sesh/sesh.toml` | `dotfiles/sesh/sesh.toml` |
| `~/.config/nvim` | `dotfiles/nvim/` (minimal Orrery profile) |
| `~/.local/bin/orrery` | `bin/orrery` |

Your `~/.gitconfig`, Cursor settings, OpenCode config, shell choice and history are not managed. The only change to `~/.zshrc` is a marked block:

```zsh
# >>> orrery initialize >>>
# Managed by Orrery. Edits inside this block are replaced on install.
[ -f "$HOME/.local/share/orrery/dotfiles/zsh/orrery.zsh" ] && source "..."
# <<< orrery initialize <<<
```

<details>
<summary><strong>Application catalog</strong></summary>

`config/applications.toml` is the source of truth. Each entry has a name, kind (`formula`, `cask`, `npm`, `manual`), package, detection hints, tier membership, category and description. Run `orrery apps --all` for the live list.

Categories: Foundation, Shell, Terminal, Editor, Toolchain, Navigation, Search, Files, Languages, Agents, Git, Appearance, Desktop.

</details>

<details>
<summary><strong>Python, PyTorch, Lua, Roblox and Node</strong></summary>

- Python 3.12 is installed through Homebrew unless a working `python3` already exists. Always use virtual environments: `python3 -m venv .venv && source .venv/bin/activate`.
- PyTorch is deliberately excluded from automatic installation because wheels are large and device-specific. Follow the official selector at [pytorch.org/get-started](https://pytorch.org/get-started/locally/) inside a project venv.
- Node is installed through Homebrew unless `node` is already present. For per-project versions, use `mise use node@22` (or the version your project requires).
- Lua, Luau and Rojo are available in the full profile or can be enabled individually.
- Roblox workspaces can be initialised with `rojo init` in a project directory; Orrery does not generate game content.

</details>

## Miyori AI workstation

Orrery's standard profile is designed to support the current Miyori AI desktop stack: Node.js (22+), pnpm (10+), Rust/Cargo, Git, and the native macOS build tools. The profile installs the Node, pnpm, and Rust toolchains; it does **not** install Goose, download AI models, or change provider credentials.

Check the native prerequisites:

```sh
xcode-select -p
node --version
pnpm --version
rustc --version
cargo --version
goose --version
```

Install Xcode Command Line Tools when needed with `xcode-select --install`. Install and configure Goose using its official project instructions. Then open your local clone with:

```sh
orrery open miyori-ai
```

See [docs/MIYORI.md](docs/MIYORI.md) for the workstation-to-Miyori checklist.

## Everyday shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl-R` | Search shell history with Atuin |
| `Ctrl-T` | Fuzzy-find files with fzf |
| `Alt-C` | Fuzzy-jump into a directory |
| `z <name>` | Jump to a frequently used directory with zoxide |
| `ll` / `lt` | List files / show a short directory tree with eza |
| `v` | Open Neovim |
| `lg` | Open Lazygit |
| `s` | Pick a tmux session with Sesh |
| `miyori` | Open the configured Miyori AI project |

## Commands

```text
orrery                       show the command map
orrery doctor                inspect tools, apps, dotfiles and auth status
orrery install [--minimal|--standard|--full] [--dry-run]
orrery update [--dry-run]    pull --ff-only, then reconcile
orrery config --validate     validate defaults, profile and user overrides
orrery config --show         print resolved configuration as JSON
orrery config --path         print your personal config path
orrery config --edit         open it in $VISUAL/$EDITOR
orrery apps [--all] [--json] list applications and detection status
orrery projects [--path]     list detected project directories
orrery open <name>           open a project in your configured editor
orrery new <name>            create a project under the configured base
orrery backups               list timestamped backups
orrery restore <id>          restore a backup safely
```

Useful aliases after a new terminal: `o`, `od`, `oi`, `oa`, `op`, `oo`, `oconfig`, `c`, `lg`, `t`, `ta`, `tn`.

<details>
<summary><strong>Doctor exit codes</strong></summary>

`orrery doctor` returns `0` when all enabled applications are detected and `1` when something is missing. It never changes your machine. GitHub CLI authentication is reported but not required.

</details>

## Configuration

Personal overrides live at `~/.config/orrery/orrery.toml`; they are created on install and never overwritten by updates. `ORRERY_CONFIG` can point to an alternate file.

```toml
[profile]
tier = "standard"

[applications]
ghostty = true
herdr = false

[development]
python = true
pytorch = false

[appearance]
theme = "orrery-violet"

[editor]
nvim_profile = "orrery" # or "lazyvim"
agent = "opencode"
visual = "cursor"

[paths]
projects = ["~/Projects", "~/Developer"]

[install]
tmux_plugins = true
shell_block = true
```

Validate with `orrery config --validate`. Unknown app names, invalid tiers and wrong value types produce clear errors. Additional shell customisation belongs in `~/.config/orrery/overrides.zsh`, which the managed block sources if present.

<details>
<summary><strong>Environment overrides</strong></summary>

| Variable | Purpose |
| --- | --- |
| `ORRERY_HOME` | bootstrap checkout directory |
| `ORRERY_ROOT` | alternate checkout root |
| `ORRERY_CONFIG` | alternate user TOML file |
| `XDG_CONFIG_HOME` | config base (default `~/.config`) |
| `XDG_STATE_HOME` | state/backups base (default `~/.local/state`) |
| `ORRERY_BIN_DIR` | CLI link directory (default `~/.local/bin`) |
| `NO_COLOR` | disable ANSI colour |
| `ORRERY_WELCOME=0` | hide the shell welcome line |

</details>

## Safety and backups

Every file or symlink Orrery replaces is moved into `~/.local/state/orrery/backups/<timestamp>/` with a JSON manifest. The shell block is copied (not moved) before being refreshed. Restore is conservative:

```sh
orrery backups
orrery restore 20260101-120000 --dry-run
orrery restore 20260101-120000
```

- Orrery-owned symlinks pointing into the checkout are removed.
- A file you changed after the backup is kept, not overwritten.
- Backups are never deleted automatically; `backup_retention_days = 0` means keep forever.

If something goes wrong, see [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

## Terminal demonstrations

These are real captured outputs (ANSI stripped) from the CLI in this repository, not mockups.

```text
$ orrery
$ orrery config --validate
```

<p align="center"><img src="assets/screenshots/cli-home.svg" alt="Real orrery CLI home output" width="760"></p>

```text
$ orrery install --dry-run --minimal
```

```text
  Orrery 1.0.0
  Your tools. Your workflow. Your universe.
──────────────────────────────────────────────────
  · Tier: minimal
  ! Dry run: no files, symlinks, or packages will be changed

  ◆ Preflight
  ✓ Homebrew: /opt/homebrew/bin/brew
  ✓ Git: git version 2.56.1
  ✓ Python: Python 3.14.2

  ◆ Applications
  ✓ git: present
  ✓ gh: present
  · starship: will install via formula
  · tmux: will install via formula
```

Full captures: [`cli-home.txt`](assets/screenshots/cli-home.txt), [`doctor.txt`](assets/screenshots/doctor.txt), [`apps.txt`](assets/screenshots/apps.txt), [`install-dry-run.txt`](assets/screenshots/install-dry-run.txt).

## Troubleshooting

<details>
<summary><strong>Homebrew is missing</strong></summary>

Install it from [brew.sh](https://brew.sh), or rerun `./install.sh --install-homebrew` to review and confirm the official installer. Orrery never uses `sudo` itself.

</details>

<details>
<summary><strong>Starship/tmux/Neovim config does not appear</strong></summary>

Open a fresh terminal. Check `orrery doctor`, then verify the symlink target with `ls -l ~/.tmux.conf`. If a symlink was backed up during a previous run, `orrery backups` lists it.

</details>

<details>
<summary><strong>Path does not include ~/.local/bin</strong></summary>

Add `export PATH="$HOME/.local/bin:$PATH"` to your own shell config outside the managed block, or call `~/.local/bin/orrery` directly.

</details>

<details>
<summary><strong>Optional app was installed unexpectedly</strong></summary>

Examine `orrery config --show` and your `~/.config/orrery/orrery.toml`. Set the app to `false` and run `orrery install`. Detection prevents duplicate installs but does not uninstall software.

</details>

## Update and uninstall

```sh
orrery update            # git pull --ff-only, then reconcile dotfiles
./uninstall.sh --dry-run # preview removal of managed links and shell block
./uninstall.sh
```

Uninstall removes only Orrery-managed symlinks and the marked shell block. It does **not** uninstall Homebrew packages, delete backups, delete your personal config, or remove the checkout. Delete `~/.local/share/orrery` manually only when you are certain.

## Compatibility

- macOS 15+ is recommended for current Homebrew support; Apple silicon is the primary target. Intel x86_64 is supported by the configuration schema but less tested.
- zsh 5.9+; macOS Terminal stays the default. Ghostty is an optional extra.
- Python 3.9+ for the CLI. macOS's `/usr/bin/python3` works through the bundled TOML fallback parser.
- CI runs shell syntax checks, unit tests, TOML/YAML parsing and dry-run on Ubuntu and macOS.

## Repository structure

```text
orrery/
├── bootstrap.sh              # one-command curl|bash entry point
├── install.sh                # local installer wrapper
├── uninstall.sh              # conservative removal
├── bin/orrery                # CLI launcher
├── config/
│   ├── orrery.toml           # defaults
│   ├── applications.toml     # application catalog
│   └── profiles/             # minimal, standard, full
├── dotfiles/                 # zsh, starship, tmux, nvim, ghostty, workmux, atuin, sesh
├── lib/orrery/               # dependency-free Python installer/CLI
├── scripts/check.sh          # local verification suite
├── tests/                    # unittest suite (temp HOME)
├── docs/                     # safety, troubleshooting, architecture
├── assets/                   # custom SVG brand and real terminal captures
└── .github/workflows/ci.yml
```

## Development

```sh
git clone https://github.com/ghostfacethegreat/orrery.git
cd orrery
PYTHONPATH=lib ./scripts/check.sh
```

The suite does not touch real dotfiles or install packages. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for module responsibilities.

## Community and independent work

Orrery is built to support an independent development practice as well as open-source collaboration. The repository includes issue and pull-request templates, a contributor guide, a Discord operating plan, and reusable client-scope and invoice templates.

- [Community and Discord plan](docs/COMMUNITY.md)
- [Small-gig and payment workflow](docs/CLIENT_WORKFLOW.md)
- [Contributor guide](CONTRIBUTING.md)

Orrery does not collect payments or store customer financial details. Payment links and sponsorship options should only be added after the maintainer has a verified provider and has checked its fees, payout rules, and eligibility.

## License

MIT — see [LICENSE](LICENSE).
