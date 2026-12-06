# Changelog

All notable changes to .Bat are documented here. This project follows
[Semantic Versioning](https://semver.org). Until the first tagged release,
the `main` branch is the development version and entries below describe
work that has landed on the branch but is not yet part of a release.

## [Unreleased]

### Added

- `dotbat theme` — list themes and switch the visual theme; the managed
  Starship prompt link is repointed (with backup) when it is .Bat-owned.
- `dotbat profile` — list profiles and switch the active tier
  (`minimal` / `standard` / `full`), optionally reconciling immediately
  with `--apply`.
- `dotbat backup` — snapshot the currently managed files without changing
  them.
- `dotbat uninstall` — native removal of .Bat-managed symlinks and the
  shell block. Homebrew packages, backups and the user config are kept.
- `dotbat tools` as an alias for `dotbat apps`; `dotbat init` as an alias
  for `dotbat setup`.
- `dotbat banner` — procedural ASCII bat artwork generated fresh per
  session from a seed (wing geometry, scallops and contour linework vary;
  always symmetric), with truecolor/256/ANSI/mono rendering and `NO_COLOR`
  support. Shown once per interactive TTY shell via the zsh integration;
  opt out with `DOTBAT_NO_BANNER=1` or `[appearance] banner = false`.
- `dotbat system` — detected system information panel (OS, host, kernel,
  uptime, shell, terminal, CPU, memory, disk, Git/Rust/Python versions,
  active profile/theme), also rendered beside the banner artwork
  (stacked on narrow terminals). Native concurrent detection; no
  fastfetch dependency. `--json` supported.
- `dotbat completions <zsh|bash|fish>` — shell completion scripts.
- Tagged-release workflow producing macOS arm64 and Linux x86_64 tarballs
  with SHA-256 checksums, and a GitHub Pages workflow for the static
  website in `website/`.
- `SUPPORT.md`, root `ROADMAP.md`, `.editorconfig`, and Dependabot
  configuration for Cargo and GitHub Actions.

### Changed

- Product branding is now **.Bat** everywhere user-facing (wordmark,
  tagline “One environment. One installation. Complete control.”, README,
  docs). The GitHub repository slug is unchanged for now and still
  resolves at `ghostfacethegreat/orrery`.
- Default configuration is `config/dotbat.toml`; the managed shell
  integration is `dotfiles/zsh/dotbat.zsh`; the built-in Neovim profile
  lives in `lua/dotbat/` and is selected with `nvim_profile = "dotbat"`.
- `install.sh` now builds and uses the native Rust binary when Cargo is
  available (the installed `dotbat` links to `target/release/dotbat`);
  the Python CLI remains the fallback.
- The Homebrew formula builds the Rust binary (`cargo install`) instead
  of wrapping Python; the Python launcher is kept in the prefix as
  `dotbat-python` (it needs a `python3` on PATH if used).

### Compatibility (existing installs)

- Pre-rebrand `~/.config/orrery/orrery.toml` and
  `~/.local/state/orrery/` are still honoured when present.
- Legacy `# >>> orrery initialize >>>` shell blocks are migrated in place
  to `# >>> dotbat initialize >>>` on the next install; uninstall removes
  either form.
- `ORRERY_*` environment variables keep working (the new `DOTBAT_*`
  names take precedence). `nvim_profile = "orrery"` is still accepted.
  Backup manifests with the old `orrery_root` field remain readable.
- `bin/orrery` and the `orrery-*` logo assets were removed; use `dotbat`.

### Fixed

- `bin/dotbat` (Python launcher) is now executable in git; previously an
  installed symlink to it could not be executed directly.
- Python `doctor` now recognises the shell block written by both the
  Python and Rust installers.

## [1.1.0] — pre-release development snapshot

The 1.1.0 version string in `Cargo.toml` / `lib/orrery` refers to the
working pre-release codebase (Python CLI plus the in-progress native Rust
CLI). No tagged GitHub release has been published under this name yet; see
the release workflow and [ROADMAP.md](ROADMAP.md).
