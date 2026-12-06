<p align="center">
  <img src="assets/bat-wordmark.svg" alt=".Bat terminal workstation" width="700">
</p>

<p align="center">
  <a href="https://github.com/ghostfacethegreat/orrery/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/ghostfacethegreat/orrery?style=for-the-badge&color=c4b5fd&label=STARS"></a>
  <a href="https://github.com/ghostfacethegreat/orrery/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ghostfacethegreat/orrery/ci.yml?branch=main&style=for-the-badge&label=CI"></a>
  <img alt="macOS" src="https://img.shields.io/badge/macOS-Apple%20Silicon-9b8cff?style=for-the-badge">
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/github/license/ghostfacethegreat/orrery?style=for-the-badge"></a>
</p>

<p align="center">
  <a href="docs/TERMINAL_GUIDE.md">Terminal guide</a> · <a href="https://github.com/ghostfacethegreat/orrery/issues">Report an issue</a>
</p>

<p align="center">
  <strong>One environment. One installation. Complete control.</strong>
  <br>
  A customizable macOS development workstation for code, school, creative projects, and AI agents.
</p>

<p align="center">
  <a href="#quick-install">Install .Bat</a> ·
  <a href="docs/TERMINAL_GUIDE.md">Terminal guide</a> ·
  <a href="docs/OPENCODE.md">Free OpenCode setup</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="docs/COMMUNITY.md">Community</a>
</p>

> The installation website is live at
> [ghostfacethegreat.github.io/orrery](https://ghostfacethegreat.github.io/orrery/)
> (source in [`website/`](website/), deployed to GitHub Pages by
> [`.github/workflows/pages.yml`](.github/workflows/pages.yml)).

---

## What is .Bat?

.Bat turns a fresh Mac terminal into a considered development environment without asking you to adopt somebody else's whole computer. It brings modern CLI tools together, configures the shell, gives you separate workspaces, and lets you select the tools and visual style you want.

It is inspired by the terminal workflow demonstrated in [this setup walkthrough](https://www.youtube.com/watch?v=QpiZOKul1U8), then organized into reproducible install profiles rather than one giant, mandatory pile of packages.

**The idea:** install once, customize in TOML, keep your existing work safe, and use the same setup across machines.

## Screenshots

Captured from the real `dotbat` 1.1.1 binary (no mockups):

<p align="center">
  <img src="assets/screenshots/cli-home.svg" alt=".Bat command map" width="640">
</p>

Plain-text captures of actual runs live in [`assets/screenshots/`](assets/screenshots/):
[`doctor.txt`](assets/screenshots/doctor.txt) ·
[`apps.txt`](assets/screenshots/apps.txt) ·
[`install-dry-run.txt`](assets/screenshots/install-dry-run.txt) ·
[`banner-seed7.txt`](assets/screenshots/banner-seed7.txt)

## Quick install

### One-command install

The full profile installs the complete video-inspired CLI set. Homebrew and Git are detected first; existing applications are not deliberately reinstalled.

```sh
curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/orrery/main/bootstrap.sh | bash -s -- --full
```

Want a lighter start? Replace `--full` with `--standard` or `--minimal`.

Preview before changing your machine:

```sh
curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/orrery/main/bootstrap.sh | bash -s -- --full --dry-run
```

The installer creates backups before replacing managed configuration. It does not switch your login shell, delete your projects, fetch model weights, or silently overwrite local Git changes.

### Homebrew install

The repository includes a Homebrew formula. Until a stable release is tagged, it is distributed through Homebrew's HEAD build:

```sh
brew tap ghostfacethegreat/orrery https://github.com/ghostfacethegreat/orrery.git
brew install --HEAD ghostfacethegreat/orrery/dotbat

dotbat install --full
```

The tap uses an explicit Git URL because this repository's current GitHub slug is still `orrery`. The code and product branding are being renamed to .Bat; the repository slug can be changed separately in GitHub Settings.

## Choose your workstation

Profiles are cumulative. Start small, then add what your day actually uses.

| Profile | Includes | Best for |
|---|---|---|
| `--minimal` | zsh, Starship, tmux, Neovim, mise, uv, zoxide, fzf, ripgrep, fd, bat, eza, jq, Python, Node, zsh suggestions and syntax highlighting | Fast, low-footprint terminal |
| `--standard` | Minimal + Atuin, Sesh, Superfile, Television, Workmux, Worktrunk, Lazygit, Git Delta, pnpm, Rustup, Rojo, Ghostty, Cursor and Nerd Font | Daily development and Miyori |
| `--full` | Standard + Pi, Herdr, TUIOS, Nushell, Go, Lua and Luau | The full terminal/agent ecosystem |

Run a profile preview:

```sh
dotbat install --minimal --dry-run
dotbat install --standard --dry-run
dotbat install --full --dry-run
```

Large or sensitive workloads remain opt-in: PyTorch, model weights, Docker images, cloud API keys, and agent permissions are never bundled into the default setup.

## The video-inspired toolset

The catalog is the source of truth. It detects commands and app bundles before attempting installation.

| Job | Tools |
|---|---|
| Terminal | macOS Terminal, optional Ghostty |
| Shell | zsh by default, optional Nushell |
| Prompt | Starship |
| Search and navigation | fzf, zoxide, Atuin, fd, ripgrep, Television |
| Files | eza, bat, Superfile, jq |
| Sessions and panes | tmux, Sesh, SessionX, Floax, TPM |
| Project isolation | Workmux, Worktrunk |
| Editors | Neovim, optional LazyVim starter, Cursor |
| Agents | OpenCode, Pi, Herdr, TUIOS; detects Goose, Hermes, Codex, Claude Code and Gemini CLI |
| Languages | Python, Node, pnpm, Rustup, Go, Lua, Luau, Rojo, uv, mise |
| Git | GitHub CLI, Git, Lazygit, Git Delta |

Some entries are optional extras or require their own initial setup. Agent runtimes are detected but are not silently authenticated. For example, Pi and OpenCode can perform privileged actions on your files, so review their own permissions and configuration.

## Free AI coding with OpenCode

OpenCode is .Bat's default terminal coding agent. You do **not** need Claude Code, a Claude subscription, or a paid OpenCode Go plan to use this workstation.

Start OpenCode from the project directory:

```sh
opencode
```

For a free hosted model, connect a provider that currently has a $0 tier, then select only a model shown as free in `/models`. The [OpenCode setup guide](docs/OPENCODE.md) covers Google AI Studio's free tier, OpenCode's rotating free-model offers, and cost guardrails.

Free tiers have quotas and can change. .Bat never installs a model, stores provider keys, adds credits, or enables auto-recharge for you.

## Work, School, Personal

Keep contexts separate without juggling three unrelated terminal setups.

After installation, these shortcuts create separate folders and open a matching tmux window or session:

```sh
bw    # ~/Projects/Work
bs    # ~/Projects/School
bp    # ~/Projects/Personal
```

Set a different parent directory with `DOTBAT_PROJECTS_HOME`. Use `dotbat open <project>` to open a project in your configured editor, and `dotbat projects` to list the directories .Bat knows about.

## Everyday command map

| Shortcut | Action |
|---|---|
| `Ctrl-R` | Search command history with Atuin |
| `Ctrl-T` | Fuzzy file picker |
| `Alt-C` | Fuzzy directory picker |
| `z <name>` | Jump to a frequent directory |
| `ll`, `lt` | Detailed list / short tree |
| `v` | Neovim |
| `lg` | Lazygit |
| `s` | Choose a Sesh session |
| `Ctrl-A`, then `|` | Split tmux pane horizontally |
| `Ctrl-A`, then `-` | Split tmux pane vertically |
| `Ctrl-A`, then `o` | SessionX picker |
| `Ctrl-A`, then `f` | Floax floating pane |
| `Ctrl-A`, then `I` | Install tmux plugins |

Full walkthrough: [docs/TERMINAL_GUIDE.md](docs/TERMINAL_GUIDE.md).

## Make it yours

Your user config is kept outside the checkout:

```sh
dotbat config --edit
```

Choose a visual preset:

```sh
dotbat theme              # list themes
dotbat theme bat-ice      # switch (updates config + managed prompt link)
```

If `~/.config/starship.toml` is not a .Bat-managed link, `dotbat theme`
updates the configuration and warns instead of touching your file — run
`dotbat install` to link the themed prompt config.

or edit the TOML directly:

```toml
[appearance]
theme = "bat-midnight" # bat-midnight | bat-ultraviolet | bat-ice
welcome = true
nerd_fonts = true
```

Personal shell additions belong in `~/.config/dotbat/overrides.zsh`. New installations keep their config at `~/.config/dotbat/dotbat.toml` and state under `~/.local/state/dotbat/`. Pre-rebrand Orrery installations are still honoured when present (`~/.config/orrery/orrery.toml`, `~/.local/state/orrery/`, legacy `# >>> orrery initialize >>>` shell block), so an update never strands previous settings or backups.

### Project-local language versions

Use mise inside each repository, not as a global guess:

```sh
mise use node@22
mise use python@3.12
```

Miyori requires Node.js 22+, pnpm 10 and the stable Rust toolchain declared in its own `rust-toolchain.toml`. See [docs/MIYORI.md](docs/MIYORI.md).

## Useful commands

```sh
dotbat                         # command map
dotbat doctor                  # diagnose your workstation
dotbat setup                   # interactive wizard (alias: dotbat init)
dotbat install --standard      # install/reconcile a profile
dotbat install --full --dry-run
dotbat update                  # fast-forward update + reconcile
dotbat config --show           # resolved configuration
dotbat config --validate       # validate preferences
dotbat config --edit           # edit your personal TOML config
dotbat theme                   # list themes
dotbat theme bat-ice           # switch theme (prompt link follows)
dotbat profile                 # list profiles (minimal/standard/full)
dotbat profile full --apply    # switch profile and reconcile
dotbat apps                    # installed/missing apps (alias: dotbat tools)
dotbat apps --all              # include optional tools
dotbat backup                  # snapshot currently managed files
dotbat backups                 # list backups
dotbat restore <backup-id>     # conservative restore
dotbat projects                # list project folders
dotbat open miyori-ai          # open a named project
dotbat banner                  # procedural startup banner + system info
dotbat banner --seed 42 --color mono --art-only
dotbat system                  # detected system information (--json too)
dotbat completions zsh         # shell completions (zsh | bash | fish)
dotbat uninstall               # remove .Bat-managed files (keeps packages/backups/config)
dotbat uninstall --dry-run     # preview uninstall
```

## Startup banner and system information

New interactive shells open with a procedurally generated ASCII bat —
fresh geometry on every session (wing span, drop, scallops and contour
linework drawn from a seed, always symmetric, never a stored banner) —
beside a panel of real detected system information. Detection is native
Rust (no fastfetch dependency), concurrent, and bounded: measured at
~19 ms of added shell-startup time on Apple Silicon. It only ever runs
in interactive TTY shells, once per session, and prints nothing when
disabled or misconfigured.

```sh
dotbat banner                 # preview it (same as startup)
dotbat banner --seed 7        # reproducible artwork for testing/sharing
dotbat system                 # just the information panel
dotbat system --json          # machine-readable
DOTBAT_NO_BANNER=1 zsh        # per-session opt-out
```

Tune it in `[appearance]` (see `dotbat config --edit`):

```toml
banner = true          # startup artwork on/off (defaults to `welcome`)
system_info = true     # show the info panel beside the artwork
banner_color = "auto"  # auto | truecolor | 256 | ansi | mono
banner_seed = 0        # 0 = random each session; pin a number to keep one design
```

Colour follows the terminal: truecolor and 256-colour are detected from
`COLORTERM`/`TERM`, `NO_COLOR` always forces monochrome, and narrow
terminals stack the panel under the artwork instead of beside it. No
serial numbers, private identifiers or environment values are collected,
nothing is transmitted, and Node's version probe is deliberately skipped
at startup (its process startup is too variable for a per-shell cost).

## Safe by design

- Detect before installing.
- Never runs `chsh` or changes your login shell.
- Never calls `sudo` for ordinary package/dotfile operations.
- Backs up managed files before replacing them.
- Preserves user content outside its marked shell block.
- Refuses to update a dirty Git checkout; no `git reset --hard`.
- Keeps PyTorch, models, Docker, provider credentials and AI permissions out of the automatic install.
- Uninstall removes only .Bat-managed symlinks and shell integration; it does not uninstall Homebrew packages.

Run `dotbat install --full --dry-run` before an install. Read [docs/SAFETY.md](docs/SAFETY.md).

## Miyori AI development

.Bat is the workstation layer; [Miyori AI](https://github.com/ghostfacethegreat/miyori-ai) remains its own product and repository. .Bat provides the Node/pnpm/Rust toolchain, Git workflow, editor and agent tools. It does not rewrite Miyori's Goose configuration or provider credentials.

See [docs/MIYORI.md](docs/MIYORI.md) for the tested toolchain expectations and build commands.

## Grow the project with us

.Bat grows through real installs, reproducible bug reports, useful contributions and clear release notes. We do not buy stars, use star bots, or fake downloads.

- ⭐ [Star the repository](https://github.com/ghostfacethegreat/orrery)
- 🐛 [Report a bug](https://github.com/ghostfacethegreat/orrery/issues/new?template=bug_report.yml)
- 🧭 [Suggest a feature](https://github.com/ghostfacethegreat/orrery/issues/new?template=feature_request.yml)
- 🛠️ [Contributing guide](CONTRIBUTING.md)
- 🌱 [Roadmap](ROADMAP.md)
- 🛡️ [Security reporting](SECURITY.md)
- 💬 [Community plan](docs/COMMUNITY.md)

Discord is planned, but no public invite exists yet. We will publish one only after the moderation and support channels are ready.

## Growth and launch

See [docs/GROWTH.md](docs/GROWTH.md) for a practical, non-spammy launch plan covering releases, discovery, docs, user feedback and community operations.

## Build and test

```sh
git clone https://github.com/ghostfacethegreat/orrery.git
cd orrery
PYTHONPATH=lib ./scripts/check.sh   # shell + Python + Rust checks
cargo test                          # native CLI tests only
```

The test suite uses temporary home/config/state directories and does not install packages or modify your real dotfiles.

The installer prefers the native Rust `dotbat` binary: `install.sh`
builds `target/release/dotbat` when Cargo is available and links that
binary, falling back to the Python CLI (`bin/dotbat`) in a plain source
checkout without a Rust toolchain. See
[docs/DEVELOPMENT_STATUS.md](docs/DEVELOPMENT_STATUS.md) for the current
migration gate and known gaps.

## Project and income boundaries

The core workstation is open source. Paid support, custom setup, scripting and automation may be offered as separate, clearly scoped services. The repository does not process payments or store card/bank details. Any payment link must come from a real, verified provider account with a confirmed payout route. No earnings or payout amount is guaranteed.

## License

MIT. See [LICENSE](LICENSE).
