# Miyori AI workstation

.Bat provides the command-line foundation for developing [Miyori AI](https://github.com/ghostfacethegreat/miyori-ai) on macOS. The standard profile installs the core language and terminal tools without touching Miyori's source tree or provider credentials.

Miyori is in active pre-alpha development. Its current source includes a persistent Goose ACP connection, SQLite-backed local sessions and transcripts, session management, streamed assistant/activity events, cancellation, and explicit permission choices. A clean native build and a real provider-backed smoke test on the target Apple Silicon Mac are still release gates. The companion library, profile editor, avatar/voice surfaces, and user-managed memory remain roadmap work.

## What the standard profile provides

- Git and GitHub CLI for source control and repository work.
- Node.js for the React, TypeScript, and Vite frontend.
- pnpm for the project package manager.
- Rustup plus the stable Rust toolchain selected by Miyori's `rust-toolchain.toml`.
- Neovim, Cursor, OpenCode, tmux, Lazygit, and worktree tools for development.
- zsh, Starship, Atuin, fzf, zoxide, and modern file/search utilities.

.Bat detects existing tools before installing packages. It does not install Goose, download model weights, change Goose/provider configuration, or run Miyori's build automatically.

## One-time macOS prerequisites

1. Install Xcode Command Line Tools when they are not present:

   ```sh
   xcode-select --install
   ```

2. Install .Bat's standard profile:

   ```sh
   dotbat install --standard
   ```

   Or use the [one-command bootstrap](../README.md#quick-install) on a new machine.

3. Open a fresh terminal and verify the toolchain:

   ```sh
   dotbat doctor
   git --version
   gh --version
   node --version
   pnpm --version
   rustc --version
   cargo --version
   ```

4. In the Miyori checkout, select the Node major required by its manifest:

   ```sh
   mise use node@22
   ```

   Miyori currently declares Node.js `>=22` and `pnpm@10.0.0`. Keep its pnpm lockfile and Rust lockfile committed. Rustup follows Miyori's stable `rust-toolchain.toml`.

5. Install and configure Goose using the upstream instructions linked from the Miyori README. .Bat intentionally leaves Goose credentials and provider settings alone.

## Open and build Miyori

From a configured .Bat project directory:

```sh
dotbat projects
dotbat open miyori-ai
```

In the Miyori checkout, the supported macOS helper is:

```sh
./scripts/dev-mac.sh
```

For manual verification:

```sh
pnpm install
pnpm test
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
```

For an actual native smoke test, launch the desktop app, connect to the already-configured Goose provider, create a session, send a short prompt, try a second turn, inspect a permission request, cancel a response, and restart the app to check session persistence. Record the macOS/Apple Silicon version and actual results; CI alone is not proof of a working native app.

## Keep the workstation lightweight

- Do not install PyTorch or model weights as part of a workstation bootstrap.
- On an 8 GB Apple Silicon machine, use an already configured hosted provider or a small model already available. Do not require large local model downloads to build or test the desktop shell.
- Use project-local dependency files and lockfiles; do not copy one project's Node or Rust dependencies into another.
- Run `dotbat install --dry-run --standard` before changing an existing machine.

Miyori's repository remains the source of truth for its architecture, dependencies, and release gates.