# Development status

Last updated: 2026-12-06

## Current runtime

| Area | Status |
| --- | --- |
| Python CLI (`lib/orrery`, 1.1.0) | Working; installed fallback when Cargo is unavailable |
| Native Rust CLI (`src/`, `dotbat`) | Primary implementation; tested |
| Rust configuration/profile/catalog loading | Implemented with Python fixture parity tests |
| Rust dry-run, backups, symlinks, shell block, restore | Implemented with tests |
| Rust `doctor`, `apps`/`tools`, `projects`, `open`, `new`, `backups`, `restore` | Implemented |
| Rust `setup` wizard (`init` alias) | Implemented for interactive terminals; non-TTY exits safely |
| Rust `update` | Implemented (git pull `--ff-only` + reconcile) |
| Rust `theme` | Implemented: list/switch, persists to user config, repoints managed Starship link |
| Rust `profile` | Implemented: list/switch tier in user config, `--apply` reconciles |
| Rust `backup` | Implemented: snapshots currently managed files without modifying them |
| Rust `uninstall` | Implemented: removes only .Bat-owned links + shell block (current or legacy markers) |
| Rust `banner` / `system` | Implemented: seeded procedural ASCII bat + native concurrent system-info detection (no fastfetch dependency); wide/narrow layouts, truecolor/256/ANSI/mono, NO_COLOR honoured; ~19 ms added shell startup measured on Apple Silicon |
| Rust `completions` | Implemented for zsh/bash/fish via clap_complete |
| Installer CLI linking | Prefers `target/release/dotbat` (built by `install.sh` when Cargo exists), else the Python launcher |
| .Bat rebrand | Done user-facing; legacy Orrery paths/markers/env vars still honoured (see CHANGELOG) |
| macOS and Ubuntu CI | Runs shell, Python and Rust checks |
| Release workflow | Tagged releases publish macOS arm64 + Linux x86_64 tarballs with SHA-256; v1.1.0 published and smoke-tested from the extracted tarball |
| Website | Static site in `website/` deployed to GitHub Pages; live at https://ghostfacethegreat.github.io/orrery/ |
| Real installation on the maintainer's M1 | Temp-HOME install/backup/restore/uninstall verified with the release binary; a real-HOME first install is still pending |

## Migration gate

The Python implementation is not removed until the Rust binary passes:

1. Fixture parity for profile/config resolution (tier/theme/nvim profile). ✅ Command-level parity is partial: the Python fallback lacks `theme`, `profile`, `backup` and `uninstall`.
2. Real install, backup and restore checks on macOS. ✅ in temporary HOMEs; ⏳ on the maintainer's real HOME
3. CI on macOS and Ubuntu. ✅ configured; results only count once pushed
4. Release artifacts with checksums and a verified rollback path. Workflow added; ⏳ first tagged release

## Known gaps

- The Python fallback CLI does not implement `theme`, `profile`, `backup`,
  `uninstall`, `banner`, `system` or `completions` (Rust-only commands).
  `uninstall.sh` delegates to the Rust binary when a release build exists
  and otherwise uses its built-in Python cleanup. The zsh startup hook
  suppresses banner errors so a Python-fallback install never breaks
  shell startup.
- `--install-homebrew` prints official instructions instead of executing the
  mutable upstream installer script.
- Interactive setup is covered by merge/non-TTY tests and an `expect`-based PTY test.
- No signed or notarized release artifacts yet.
- The GitHub repository slug is still `ghostfacethegreat/orrery`; renaming
  it to `.Bat` is a separate owner action (GitHub redirects old URLs).
- GitHub Pages deployment requires pushing `website/` and enabling Pages
  with the GitHub Actions source.

## Verification commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
./scripts/check.sh
```
