# Troubleshooting

## `brew: command not found`

Orrery requires Homebrew for formula and cask installs. Install from https://brew.sh, then rerun `orrery install`. If you trust the official installer, `./install.sh --install-homebrew` offers an explicit prompt.

## `orrery: command not found`

Add `~/.local/bin` to your `PATH` in a shell file **outside** the Orrery markers, or run `~/.local/bin/orrery` directly. New terminals load the managed block automatically.

## `zsh: permission denied: ~/.local/bin/orrery`

Run `chmod +x ~/.local/bin/orrery`. The symlink inherits the executable bit from `bin/orrery` in the checkout.

## Missing glyphs in the prompt

Enable the Nerd Font with `orrery install` (the `nerd-font` cask is in the standard tier) and set your terminal font to `JetBrains Mono Nerd Font`.

## An app shows `missing` but is installed

Detection uses both PATH commands and common macOS app paths. If you installed a tool in an unusual location, add its directory to `PATH` or use the catalog's `detect_paths` mechanism in a local checkout. Open an issue with the app name and install location.

## Shell block duplicated

`apply_shell_block` replaces content between `# >>> orrery initialize >>>` and `# <<< orrery initialize <<<`. If a manual edit removed one marker, Orrery appends a fresh block and leaves the orphaned text untouched. Search `~/.zshrc` and remove the stray lines manually.

## Restoring did not overwrite my file

That is intentional. Orrery only restores paths that are absent or still owned by it. See `docs/SAFETY.md`.

## Tests fail on a machine with no network

All unit tests are offline. `scripts/check.sh` parses local TOML/YAML only; it does not fetch plugins or Homebrew indexes.
