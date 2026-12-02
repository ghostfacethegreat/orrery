# Miyori AI workstation

Orrery provides the command-line foundation for developing [Miyori AI](https://github.com/ghostfacethegreat/miyori-ai) on macOS. The standard profile installs the core language and terminal tools without touching Miyori's source tree or provider credentials.

## What the standard profile provides

- Git and GitHub CLI for source control and repository work.
- Node.js for the React, TypeScript, and Vite frontend.
- pnpm for the project package manager.
- Rustup plus the stable Rust toolchain selected by Miyori's `rust-toolchain.toml`.
- Neovim, Cursor, OpenCode, tmux, Lazygit, and worktree tools for development.
- zsh, Starship, Atuin, fzf, zoxide, and modern file/search utilities.

Orrery detects existing tools before installing packages. It does not install Goose, download model weights, change Goose/provider configuration, or run Miyori's build automatically.

## One-time macOS prerequisites

1. Install Xcode Command Line Tools when they are not present:

   ```sh
   xcode-select --install
   ```

2. Install Orrery's standard profile:

   ```sh
   ./install.sh --standard
   ```

   Or use the [one-command bootstrap](../README.md#install) on a new machine.

3. Open a fresh terminal and verify the toolchain:

   ```sh
   orrery doctor
   git --version
   gh --version
   node --version
   pnpm --version
   rustc --version
   cargo --version
   ```

4. Install and configure Goose using the upstream instructions linked from the Miyori README. Orrery intentionally leaves its credentials and provider settings alone.

## Open and build Miyori

From a configured Orrery project directory:

```sh
orrery projects
orrery open miyori-ai
```

In the Miyori checkout:

```sh
pnpm install
pnpm test
pnpm build
```

For Rust checks:

```sh
cd src-tauri
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

For the native development application, follow Miyori's current `scripts/dev-mac.sh` instructions in its README. Build prerequisites and commands can change independently of Orrery, so the Miyori repository remains the source of truth.

## Keep the workstation lightweight

- Do not install PyTorch or model weights as part of a workstation bootstrap.
- Use project-local dependency files and lockfiles; do not copy one project's Node or Rust dependencies into another.
- Miyori's `package.json` already declares Node.js `>=22` and pnpm `10.0.0`; `rust-toolchain.toml` selects Rust stable with `rustfmt` and `clippy`. To pin the Node major in the local checkout, run `mise use node@22`. Orrery activates mise in zsh.
- Run `orrery install --dry-run --standard` before changing an existing machine.
