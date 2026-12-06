"""Idempotent installer for .Bat."""

from __future__ import annotations

import os
import shutil
import time
from typing import Dict, List, Optional

from . import __version__
from .backup import BackupSession, apply_shell_block, link_path
from .brew import Brew, BrewError, is_installed
from .config import Config, load
from .state import Paths, load_state, save_state
from .util import (
    command_output,
    display_path,
    ensure_dir,
    fail,
    info,
    ok,
    prompt_yes,
    rule,
    say,
    step,
    warn,
    which,
)

MANAGED_TARGETS = {
    ".config/starship.toml": "dotfiles/starship/starship.toml",
    ".tmux.conf": "dotfiles/tmux/tmux.conf",
    ".config/ghostty/config": "dotfiles/ghostty/config",
    ".config/workmux/config.yaml": "dotfiles/workmux/config.yaml",
    ".config/atuin/config.toml": "dotfiles/atuin/config.toml",
    ".config/sesh/sesh.toml": "dotfiles/sesh/sesh.toml",
}


class Installer:
    def __init__(
        self,
        tier: Optional[str] = None,
        dry_run: bool = False,
        install_homebrew: bool = False,
        yes: bool = False,
        root: Optional[str] = None,
    ) -> None:
        self.paths = Paths()
        self.paths.repo = root or self.paths.repo
        self.paths.ensure()
        self.dry_run = dry_run
        self.install_homebrew = install_homebrew
        self.yes = yes
        self.config = load(root=self.paths.repo, profile=tier)
        self.brew = Brew()
        self.session = BackupSession(self.paths, note="install", dry_run=dry_run)
        self.actions: List[str] = []
        self.warnings: List[str] = []

    def run(self) -> int:
        self._banner()
        self._preflight()
        self._install_apps()
        # Always finish the backup session so files captured before a
        # failure still get a manifest and stay restorable.
        try:
            self._link_dotfiles()
            self._setup_shell()
            self._install_tmux_plugins()
            self._link_cli()
            self._ensure_user_config()
        finally:
            backup_dir = self.session.finish()
        self._write_state(backup_dir)
        self._summary(backup_dir)
        return 0

    def _banner(self) -> None:
        say()
        say("  .Bat " + __version__)
        say("  One environment. One installation. Complete control.")
        rule()
        info("Tier: {0}".format(self.config.tier))
        info("Root: {0}".format(display_path(self.paths.repo)))
        if self.dry_run:
            warn("Dry run: no files, symlinks, or packages will be changed")
        say()

    def _preflight(self) -> None:
        step("Preflight")
        if not self.brew.available:
            warn("Homebrew was not found")
            if self.install_homebrew and not self.dry_run:
                self._bootstrap_homebrew()
            elif self.install_homebrew and self.dry_run:
                info("Would install Homebrew from https://brew.sh")
            else:
                info("Install Homebrew: https://brew.sh")
                info("Or rerun with --install-homebrew after reviewing the installer")
        else:
            ok("Homebrew: {0}".format(self.brew.executable))

        if which("git"):
            ok("Git: {0}".format(command_output(["git", "--version"])))
        else:
            warn("Git is not on PATH")

        if which("python3"):
            ok("Python: {0}".format(command_output(["python3", "--version"])))
        else:
            warn("python3 is not on PATH; .Bat CLI requires Python 3")

        say()

    def _bootstrap_homebrew(self) -> None:
        script = "/bin/bash"
        installer = "https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh"
        if not self.yes:
            approved = prompt_yes("Install Homebrew from brew.sh?", default=False)
            if not approved:
                warn("Skipping Homebrew install; package installs may be unavailable")
                return
        step("Installing Homebrew")
        import subprocess

        proc = subprocess.run([script, "-c", 'NONINTERACTIVE=1 /bin/bash -c "$(curl -fsSL {0})"'.format(installer)])
        if proc.returncode != 0:
            raise BrewError("Homebrew installation failed")
        self.brew = Brew()
        if not self.brew.available:
            raise BrewError("Homebrew installed but brew was not found on PATH")
        ok("Homebrew installed")

    def _install_apps(self) -> None:
        step("Applications")
        enabled = self.config.enabled_apps
        formulae: List[str] = []
        casks: List[str] = []
        npm_packages: List[str] = []

        for app in enabled:
            if is_installed(app, self.brew):
                ok("{0}: present".format(app.name))
                continue
            if app.kind == "manual":
                warn("{0}: manual install required ({1})".format(app.name, app.url or "see docs"))
                self.warnings.append("{0} requires manual installation".format(app.name))
                continue
            if app.kind in ("formula", "cask") and not self.brew.available:
                warn("{0}: skipped (Homebrew unavailable)".format(app.name))
                self.warnings.append("{0} skipped because Homebrew is unavailable".format(app.name))
                continue
            if app.kind == "npm" and not which("npm"):
                warn("{0}: skipped (npm unavailable)".format(app.name))
                self.warnings.append("{0} skipped because npm is unavailable".format(app.name))
                continue
            info("{0}: will install via {1}".format(app.name, app.kind))
            if app.kind == "formula":
                formulae.append(app.package)
            elif app.kind == "cask":
                casks.append(app.package)
            elif app.kind == "npm":
                npm_packages.append(app.package)

        if formulae:
            step("Installing Homebrew formulae")
            try:
                self.brew.install_formulae(formulae, dry_run=self.dry_run)
                for pkg in formulae:
                    ok(pkg)
            except BrewError as exc:
                fail(str(exc))
                self.warnings.append(str(exc))
        if casks:
            step("Installing Homebrew casks")
            try:
                self.brew.install_casks(casks, dry_run=self.dry_run)
                for pkg in casks:
                    ok(pkg)
            except BrewError as exc:
                fail(str(exc))
                self.warnings.append(str(exc))
        if npm_packages:
            step("Installing npm packages")
            for pkg in npm_packages:
                cmd = ["npm", "install", "-g", "--ignore-scripts", pkg]
                if self.dry_run:
                    info("$ " + " ".join(cmd))
                    continue
                import subprocess

                proc = subprocess.run(cmd)
                if proc.returncode == 0:
                    ok(pkg)
                else:
                    warn("Failed to install {0}".format(pkg))
                    self.warnings.append("npm install failed for {0}".format(pkg))
        say()

    def _link_dotfiles(self) -> None:
        step("Dotfiles")
        for destination_rel, source_rel in MANAGED_TARGETS.items():
            source = os.path.join(self.paths.repo, source_rel)
            if destination_rel == ".config/starship.toml":
                themed = os.path.join(self.paths.repo, "dotfiles", "starship", "themes", self.config.theme + ".toml")
                if os.path.isfile(themed):
                    source = themed
            destination = os.path.join(self.paths.home, destination_rel)
            if not os.path.exists(source):
                warn("Missing source: {0}".format(source_rel))
                continue
            try:
                result = link_path(source, destination, self.session, dry_run=self.dry_run)
            except Exception as exc:
                warn("Could not link {0}: {1}".format(destination_rel, exc))
                self.warnings.append("link failed for {0}".format(destination_rel))
                continue
            if result == "unchanged":
                ok("{0}: up to date".format(destination_rel))
            elif result == "planned":
                info("{0}: would link".format(destination_rel))
            else:
                ok("{0}: linked".format(destination_rel))

        self._link_neovim()
        say()

    def _link_neovim(self) -> None:
        profile = self.config.nvim_profile
        if profile == "lazyvim":
            info("Neovim profile: lazyvim (managed by user/LazyVim starter; .Bat will not overwrite ~/.config/nvim)")
            return
        source = os.path.join(self.paths.repo, "dotfiles", "nvim")
        destination = os.path.join(self.paths.home, ".config", "nvim")
        result = link_path(source, destination, self.session, dry_run=self.dry_run)
        if result == "unchanged":
            ok("~/.config/nvim: up to date")
        elif result == "planned":
            info("~/.config/nvim: would link")
        else:
            ok("~/.config/nvim: linked")

    def _setup_shell(self) -> None:
        step("Shell integration")
        if not self.config.data.get("install", {}).get("shell_block", True):
            info("Shell block disabled by config")
            say()
            return
        shell_file = os.path.join(self.paths.home, ".zshrc")
        modern_zsh = os.path.join(self.paths.repo, "dotfiles", "zsh", "dotbat.zsh")
        source_file = (
            modern_zsh
            if os.path.exists(modern_zsh)
            else os.path.join(self.paths.repo, "dotfiles", "zsh", "orrery.zsh")
        )
        result = apply_shell_block(shell_file, source_file, self.session, dry_run=self.dry_run)
        if result == "unchanged":
            ok("~/.zshrc: .Bat block present")
        elif result == "appended":
            ok("~/.zshrc: .Bat block appended")
        else:
            ok("~/.zshrc: .Bat block updated")
        say()

    def _install_tmux_plugins(self) -> None:
        if not self.config.data.get("install", {}).get("tmux_plugins", True):
            return
        if not self.config.enabled("tmux"):
            return
        step("tmux plugins")
        tpm_dir = os.path.join(self.paths.home, ".tmux", "plugins", "tpm")
        if os.path.isdir(tpm_dir):
            ok("TPM: present")
        elif self.dry_run:
            info("Would clone TPM to {0}".format(display_path(tpm_dir)))
        elif which("git"):
            ensure_dir(os.path.dirname(tpm_dir))
            import subprocess

            proc = subprocess.run(["git", "clone", "--depth=1", "https://github.com/tmux-plugins/tpm", tpm_dir])
            if proc.returncode == 0:
                ok("TPM installed")
            else:
                warn("TPM clone failed; tmux plugins can be installed manually")
                self.warnings.append("TPM clone failed")
        else:
            warn("git unavailable; cannot install TPM")
        info("Inside tmux, press prefix + I to install plugins")
        say()

    def _link_cli(self) -> None:
        step("CLI")

        def _is_python_launcher(path: str) -> bool:
            try:
                with open(path, "rb") as handle:
                    head = handle.read(128)
            except OSError:
                return False
            return head.startswith(b"#!") and b"python" in head

        # Prefer a native binary shipped in this checkout (release
        # tarball root, then a Cargo release build); fall back to the
        # Python launcher (`bin/dotbat`) in a plain source checkout.
        tarball = os.path.join(self.paths.repo, "dotbat")
        release = os.path.join(self.paths.repo, "target", "release", "dotbat")
        if os.path.isfile(tarball) and not _is_python_launcher(tarball):
            bin_source = tarball
        elif os.path.isfile(release):
            bin_source = release
        else:
            bin_source = os.path.join(self.paths.repo, "bin", "dotbat")
        bin_target = os.path.join(self.paths.bin_dir, "dotbat")
        ensure_dir(self.paths.bin_dir)
        result = link_path(bin_source, bin_target, self.session, dry_run=self.dry_run)
        if result == "unchanged":
            ok("~/.local/bin/dotbat: up to date")
        elif result == "planned":
            info("~/.local/bin/dotbat: would link")
        else:
            ok("~/.local/bin/dotbat: linked")
        say()

    def _ensure_user_config(self) -> None:
        step("User config")
        path = self.paths.user_config()
        if os.path.exists(path):
            ok("{0}: preserved".format(display_path(path)))
            say()
            return
        modern_template = os.path.join(self.paths.repo, "config", "dotbat.toml")
        template = (
            modern_template
            if os.path.exists(modern_template)
            else os.path.join(self.paths.repo, "config", "orrery.toml")
        )
        if self.dry_run:
            info("Would create {0}".format(display_path(path)))
            say()
            return
        ensure_dir(os.path.dirname(path))
        shutil.copy2(template, path)
        ok("{0}: created".format(display_path(path)))
        say()

    def _write_state(self, backup_dir: Optional[str]) -> None:
        if self.dry_run:
            return
        state = load_state(self.paths)
        state.update(
            {
                "version": __version__,
                "tier": self.config.tier,
                "root": self.paths.repo,
                "installed_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
                "last_backup": backup_dir or state.get("last_backup"),
            }
        )
        save_state(state, self.paths)

    def _summary(self, backup_dir: Optional[str]) -> None:
        rule()
        if self.dry_run:
            ok("Dry run complete")
        else:
            ok(".Bat install complete")
        if backup_dir:
            info("Backup: {0}".format(display_path(backup_dir)))
        if self.warnings:
            warn("Warnings:")
            for item in self.warnings:
                info("- {0}".format(item))
        say()
        info("Next: open a new terminal, or run: source ~/.zshrc")
        info("Then: dotbat doctor")
        say()


def install(**kwargs) -> int:
    return Installer(**kwargs).run()
