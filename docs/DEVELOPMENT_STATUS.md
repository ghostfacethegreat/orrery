# Development status

Last updated: 2026-12-05

## Current runtime

| Area | Status |
| --- | --- |
| Python CLI (`lib/orrery`, 1.1.0) | Working; remains the installed fallback |
| Native Rust CLI (`src/`, `dotbat`) | Foundation and installer parity in progress |
| Rust configuration/profile/catalog loading | Implemented with Python fixture parity tests |
| Rust dry-run, backups, symlinks, shell block, restore | Implemented with tests |
| Rust `doctor`, `apps`, `projects`, `open`, `new`, `backups`, `restore` | Implemented |
| Rust `setup` wizard | Implemented for interactive terminals; non-TTY exits safely |
| Rust `update` | Implemented (git pull `--ff-only` + reconcile) |
| macOS and Ubuntu CI | Runs shell, Python and Rust checks |
| Stable release / Homebrew pinned formula | Not done |
| Real installation on the maintainer's M1 | Not verified in this session |

## Migration gate

The Python implementation is not removed until the Rust binary passes:

1. Fixture parity for every profile and documented command.
2. Real install, backup and restore checks on macOS.
3. CI on macOS and Ubuntu.
4. Release artifacts with checksums and a verified rollback path.

## Known gaps

- `dotbat setup` saves `[workspaces]` roots alongside `paths.projects`; the
  Python schema ignores the extra table but does not yet read it directly.
- The native installer links `bin/dotbat` (the Python launcher) into
  `~/.local/bin` until the Rust binary is the verified default.
- `--install-homebrew` prints official instructions instead of executing the
  mutable upstream installer script.
- Interactive setup is covered by merge/non-TTY tests and an `expect`-based PTY test.
- No signed or notarized release artifacts yet.

## Verification commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
./scripts/check.sh
```
