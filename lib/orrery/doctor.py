"""Environment diagnostics for .Bat."""

from __future__ import annotations

import os
import platform
import shutil
from typing import List, Tuple

from . import __version__
from .brew import Brew, brew_version, gh_authenticated, is_installed
from .config import load
from .state import Paths, load_state
from .util import STYLE, command_output, display_path, ok, rule, say, warn


def run_doctor(root: str = None) -> int:
    paths = Paths()
    if root:
        paths.repo = root
    config = load(root=paths.repo)
    brew = Brew()
    state = load_state(paths)

    say()
    say(STYLE.heading(".Bat Doctor"))
    rule()
    _row(".Bat", __version__)
    _row("macOS", platform.mac_ver()[0] or platform.platform())
    _row("Arch", platform.machine())
    _row("Shell", os.environ.get("SHELL", ""))
    _row("Repo", display_path(paths.repo))
    _row("User config", display_path(paths.user_config()))
    _row("State", display_path(paths.state_file) if os.path.exists(paths.state_file) else "missing")
    say()

    say(STYLE.heading("Core tools"))
    rule()
    _check("Homebrew", brew.available, brew_version(brew) or brew.executable or "not found")
    _check("git", bool(shutil.which("git")), command_output(["git", "--version"]))
    _check("gh", bool(shutil.which("gh")), command_output(["gh", "--version"]).splitlines()[0] if shutil.which("gh") else "not found")
    auth = gh_authenticated()
    if auth is True:
        _check("gh auth", True, "authenticated")
    elif auth is False:
        _check("gh auth", False, "not authenticated")
    else:
        _check("gh auth", False, "gh unavailable")
    _check("python3", bool(shutil.which("python3")), command_output(["python3", "--version"]))
    _check("node", bool(shutil.which("node")), command_output(["node", "--version"]))
    _check("zsh", bool(shutil.which("zsh")), command_output(["zsh", "--version"]))
    say()

    say(STYLE.heading("Enabled applications"))
    rule()
    missing: List[str] = []
    for selection in config.selections:
        if not selection.enabled:
            continue
        present = is_installed(selection.app, brew)
        detail = selection.app.command or selection.app.app_path or selection.app.package
        _check(selection.app.name, present, detail)
        if not present:
            missing.append(selection.app.name)
    say()

    say(STYLE.heading("Dotfiles"))
    rule()
    checks = [
        ("~/.zshrc block", _has_block(os.path.join(paths.home, ".zshrc"))),
        ("~/.config/starship.toml", os.path.exists(os.path.join(paths.home, ".config", "starship.toml"))),
        ("~/.tmux.conf", os.path.exists(os.path.join(paths.home, ".tmux.conf"))),
        ("~/.config/nvim", os.path.exists(os.path.join(paths.home, ".config", "nvim"))),
        ("~/.config/workmux/config.yaml", os.path.exists(os.path.join(paths.home, ".config", "workmux", "config.yaml"))),
    ]
    for label, present in checks:
        _check(label, present, "present" if present else "missing")
    say()

    if missing:
        warn("Missing enabled apps: {0}".format(", ".join(missing)))
        say("  Run: dotbat install")
    else:
        ok("All enabled applications are present")
    say()
    return 0 if not missing else 1


def _has_block(path: str) -> bool:
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as handle:
            text = handle.read()
    except OSError:
        return False
    return (
        "# >>> dotbat initialize >>>" in text and "# <<< dotbat initialize <<<" in text
    ) or (
        "# >>> orrery initialize >>>" in text and "# <<< orrery initialize <<<" in text
    )


def _row(label: str, value: str) -> None:
    say("  {0:<14} {1}".format(STYLE.muted(label), value))


def _check(label: str, present: bool, detail: str) -> None:
    mark = STYLE.ok("✓") if present else STYLE.fail("×")
    say("  {0} {1:<16} {2}".format(mark, label, STYLE.muted(detail)))
