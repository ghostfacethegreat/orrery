"""Homebrew and application detection. No sudo, no shell invocation."""

from __future__ import annotations

import os
import shutil
from typing import Iterable, List, Optional, Sequence, Set

from .config import App
from .util import expand, run, which

HOMEBREW_CANDIDATES = ("/opt/homebrew/bin/brew", "/usr/local/bin/brew", "/home/linuxbrew/.linuxbrew/bin/brew")


class BrewError(RuntimeError):
    pass


class Brew:
    def __init__(self, executable: Optional[str] = None):
        self.executable = executable or self.detect()
        self._formulae: Optional[Set[str]] = None
        self._casks: Optional[Set[str]] = None

    @staticmethod
    def detect() -> Optional[str]:
        found = which("brew")
        if found:
            return found
        for candidate in HOMEBREW_CANDIDATES:
            if os.path.isfile(candidate) and os.access(candidate, os.X_OK):
                return candidate
        return None

    @property
    def available(self) -> bool:
        return bool(self.executable)

    @property
    def prefix(self) -> str:
        if not self.executable:
            return ""
        return os.path.dirname(os.path.dirname(self.executable))

    def _list(self, kind: str) -> Set[str]:
        if not self.executable:
            return set()
        flag = "--formula" if kind == "formula" else "--cask"
        proc = run([self.executable, "list", flag, "-1"])
        if proc.returncode != 0:
            return set()
        return {line.strip() for line in (proc.stdout or "").splitlines() if line.strip()}

    @property
    def formulae(self) -> Set[str]:
        if self._formulae is None:
            self._formulae = self._list("formula")
        return self._formulae

    @property
    def casks(self) -> Set[str]:
        if self._casks is None:
            self._casks = self._list("cask")
        return self._casks

    def has_formula(self, name: str) -> bool:
        # ``python@3.12`` is listed as ``python@3.12``; versioned aliases matter.
        return name in self.formulae

    def has_cask(self, name: str) -> bool:
        return name in self.casks

    def outdated(self, names: Iterable[str]) -> List[str]:
        if not self.executable:
            return []
        proc = run([self.executable, "outdated", "--formula", "-1"])
        if proc.returncode not in (0, 1):
            return []
        available = {line.strip() for line in (proc.stdout or "").splitlines() if line.strip()}
        return sorted(set(names) & available)

    def install_formulae(self, packages: Sequence[str], dry_run: bool = False) -> int:
        if not packages:
            return 0
        if not self.executable:
            raise BrewError("Homebrew is not installed")
        command = [self.executable, "install", "--formula"] + list(packages)
        return self._execute(command, dry_run)

    def install_casks(self, packages: Sequence[str], dry_run: bool = False) -> int:
        if not packages:
            return 0
        if not self.executable:
            raise BrewError("Homebrew is not installed")
        command = [self.executable, "install", "--cask"] + list(packages)
        return self._execute(command, dry_run)

    def upgrade(self, packages: Sequence[str], casks: bool = False, dry_run: bool = False) -> int:
        if not packages:
            return 0
        if not self.executable:
            raise BrewError("Homebrew is not installed")
        command = [self.executable, "upgrade"]
        if casks:
            command.append("--cask")
        command += list(packages)
        return self._execute(command, dry_run)

    def update_index(self, dry_run: bool = False) -> int:
        if not self.executable:
            raise BrewError("Homebrew is not installed")
        return self._execute([self.executable, "update"], dry_run)

    def _execute(self, command: List[str], dry_run: bool) -> int:
        if dry_run:
            print("  $ " + " ".join(command))
            return 0
        env = {"HOMEBREW_NO_ENV_HINTS": "1", "HOMEBREW_NO_INSTALL_CLEANUP": "1"}
        merged = os.environ.copy()
        merged.update(env)
        import subprocess

        proc = subprocess.run(command, env=merged)
        if proc.returncode != 0:
            raise BrewError("Command failed ({0}): {1}".format(proc.returncode, " ".join(command)))
        self._formulae = None
        self._casks = None
        return proc.returncode


def detect_paths(app: App) -> List[str]:
    paths = []
    for candidate in (app.app_path,) + tuple(app.detect_paths):
        if candidate:
            paths.append(expand(candidate))
            if not os.path.isabs(candidate):
                paths.append(os.path.abspath(candidate))
    # Always consider the conventional Applications folders for .app bundles.
    if app.app_path.endswith(".app"):
        name = os.path.basename(app.app_path)
        paths.extend([os.path.join("/Applications", name), os.path.join(os.path.expanduser("~/Applications"), name)])
    return list(dict.fromkeys(paths))


def is_installed(app: App, brew: Optional[Brew] = None) -> bool:
    """Detect an application regardless of how it was installed."""
    if app.command and which(app.command):
        return True
    for path in detect_paths(app):
        if os.path.exists(path):
            return True
    if brew and app.kind == "formula" and brew.has_formula(app.package):
        return True
    if brew and app.kind == "cask" and brew.has_cask(app.package):
        return True
    if app.kind == "npm" and app.command and which(app.command):
        return True
    return False


def installer_available(app: App, brew: Optional[Brew] = None, npm_available: Optional[bool] = None) -> bool:
    if app.kind == "manual":
        return False
    if app.kind in ("formula", "cask"):
        return bool(brew and brew.available)
    if app.kind == "npm":
        return bool(npm_available if npm_available is not None else which("npm"))
    return False


def install_command(app: App) -> str:
    if app.kind == "manual":
        return "see {0}".format(app.url or "vendor documentation")
    return app.install_command


def brew_version(brew: Brew) -> str:
    if not brew.available:
        return ""
    proc = run([brew.executable, "--version"])
    return (proc.stdout or "").splitlines()[0] if proc.returncode == 0 else ""


def node_version() -> str:
    proc = run(["node", "--version"])
    return (proc.stdout or "").strip() if proc.returncode == 0 else ""


def npm_version() -> str:
    proc = run(["npm", "--version"])
    return (proc.stdout or "").strip() if proc.returncode == 0 else ""


def git_version() -> str:
    proc = run(["git", "--version"])
    return (proc.stdout or "").strip() if proc.returncode == 0 else ""


def gh_authenticated() -> Optional[bool]:
    if not shutil.which("gh"):
        return None
    proc = run(["gh", "auth", "status"])
    if proc.returncode == 0:
        return True
    stderr = (proc.stderr or "") + (proc.stdout or "")
    if "not logged" in stderr.lower() or "authentication" in stderr.lower():
        return False
    return False
