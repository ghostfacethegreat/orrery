# .Bat terminal guide

.Bat is a profile-driven workstation layer over Homebrew, zsh, Starship, tmux and a curated set of command-line tools. Use macOS Terminal by default; Ghostty is an optional terminal app.

## First launch

Open a new terminal after installing. Run:

```sh
dotbat
dotbat doctor
dotbat apps
dotbat config --show
```

The installer keeps your existing login shell, Git identity, Cursor/OpenCode settings and unrelated dotfiles. It creates backups before replacing managed paths.

## Pick an install profile

```sh
dotbat install --minimal --dry-run
dotbat install --standard --dry-run
dotbat install --full --dry-run
```

- **Minimal** is the light terminal baseline: zsh integration, Starship, fzf, zoxide, mise, uv, tmux, Neovim, and file/search utilities.
- **Standard** adds the day-to-day development tools, Git UI/diff tools, Sesh, Workmux, Worktrunk, Ghostty, Cursor, pnpm and Rustup.
- **Full** adds the reference video's optional agent/multiplexer ecosystem: Pi, Herdr, TUIOS, Nushell, plus Lua and Luau.

Review the dry-run before dropping `--dry-run`. Models, PyTorch, Docker, and GPU runtimes are never pulled in automatically.

## Everyday shell shortcuts

| Command / key | What it does |
|---|---|
| `Ctrl-R` | Search shell history with Atuin |
| `Ctrl-T` | Fuzzy-find files with fzf |
| `Alt-C` | Fuzzy-select a directory |
| `z downloads` | Jump to a frequently used path with zoxide |
| `zi dotfiles` | Interactively choose a matching directory |
| `ll`, `lt` | List files / short tree with eza |
| `v` | Open Neovim |
| `lg` | Open Lazygit |
| `s` | Choose a saved Sesh session |
| `bw` | Open or create the Work workspace |
| `bs` | Open or create the School workspace |
| `bp` | Open or create the Personal workspace |

Workspace folders live under `~/Projects/Work`, `~/Projects/School`, and `~/Projects/Personal` by default. Each opens in its own tmux window or named session when tmux is installed. Set `DOTBAT_PROJECTS_HOME` to use another parent folder.

## tmux

The default prefix is `Ctrl-A`.

| Keys | Action |
|---|---|
| `Ctrl-A` then `|` | Split horizontally |
| `Ctrl-A` then `-` | Split vertically |
| `Ctrl-A` then `c` | New window |
| `Ctrl-A` then `o` | SessionX picker |
| `Ctrl-A` then `f` | Floax floating pane |
| `Ctrl-A` then `I` | Install/update TPM plugins |

The included config uses tmux-resurrect, continuum, SessionX and Floax. You can edit `~/.tmux.conf` through the repository's symlink or your own fork.

## Agent and worktree flow

- `workmux dashboard` shows agent worktrees and Git state.
- `workmux add <feature>` creates a worktree/session using your configured agent.
- `wt` manages Git worktrees with Worktrunk.
- `pi` starts the Pi coding agent when the full profile is installed.
- `opencode` remains available as an alternative.
- `herdr` and `tuios` are optional full-profile terminal/workspace tools.

Agent tools can execute commands and change files. Review each tool's permission model before using it on important data. In particular, Pi may run with broad local permissions depending on configuration.

## OpenCode: free-first setup

OpenCode is the default coding agent in .Bat. Run `opencode` from the repository you want to work on. You do not need Claude Code installed or a Claude subscription.

For hosted inference, use a provider's explicitly free tier and choose a model marked **Free** or **$0** in `/models`. See [the OpenCode free setup guide](OPENCODE.md) for the current provider steps and privacy/cost caveats.

## Neovim and LazyVim

The built-in Neovim config is the safe default. To use LazyVim, back up an existing `~/.config/nvim` first, then follow the [official starter instructions](https://www.lazyvim.org/installation) and set:

```toml
[editor]
nvim_profile = "lazyvim"
```

With `lazyvim` selected, .Bat detects Neovim but deliberately does not overwrite `~/.config/nvim`. Do not run the starter clone over an existing config without backing it up.

## Themes and personal customization

Edit your user configuration:

```sh
dotbat config --edit
```

Choose a Starship palette:

```toml
[appearance]
theme = "bat-midnight" # bat-midnight | bat-ultraviolet | bat-ice
welcome = true
nerd_fonts = true
```

Personal shell additions belong in `~/.config/dotbat/overrides.zsh`. Do not edit the managed block in `~/.zshrc`; it is refreshed when .Bat updates.

## Project-local language versions

Use mise to pin runtimes inside each project, not globally:

```sh
mise use node@22
mise use python@3.12
```

For Miyori AI, Node.js 22+, pnpm 10 and the committed Rust stable toolchain are the relevant baseline. Rustup follows `rust-toolchain.toml`; Xcode Command Line Tools are also required for native macOS builds.

## Nu and structured data

Nushell is included in the full profile as an optional second shell. Keep zsh as the interactive default, then launch `nu` when you want structured JSON/YAML/SQLite pipelines. A shell switch is a choice, not a permanent migration.
