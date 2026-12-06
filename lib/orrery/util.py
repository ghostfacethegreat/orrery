"""Shared helpers: paths, subprocesses, logging and small formatting utilities."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
from typing import Any, Dict, Iterable, List, Optional, Sequence


def repo_root() -> str:
    """Absolute path of the .Bat checkout."""
    override = os.environ.get("DOTBAT_ROOT") or os.environ.get("ORRERY_ROOT")
    if override:
        return os.path.abspath(os.path.expanduser(override))
    return os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def home() -> str:
    return os.path.abspath(os.path.expanduser(os.environ.get("HOME") or "~"))


def env_path(name: str, default: str) -> str:
    value = os.environ.get(name)
    if value:
        return os.path.abspath(os.path.expanduser(value))
    return os.path.join(home(), default)


def config_home() -> str:
    return env_path("XDG_CONFIG_HOME", ".config")


def state_home() -> str:
    return env_path("XDG_STATE_HOME", os.path.join(".local", "state"))


def data_home() -> str:
    return env_path("XDG_DATA_HOME", os.path.join(".local", "share"))


def expand(path: str) -> str:
    path = os.path.expandvars(os.path.expanduser(path))
    return os.path.abspath(path)


def ensure_dir(path: str) -> str:
    os.makedirs(path, exist_ok=True)
    return path


def which(command: str) -> Optional[str]:
    """Locate a command, including Orrery's install bin directory."""
    found = shutil.which(command)
    if found:
        return found
    candidate = os.path.join(home(), ".local", "bin", command)
    if os.path.isfile(candidate) and os.access(candidate, os.X_OK):
        return candidate
    return None


def app_exists(path: str) -> bool:
    if not path:
        return False
    candidates = [expand(path), os.path.join("/Applications", os.path.basename(path)),
                  os.path.join(home(), "Applications", os.path.basename(path))]
    return any(os.path.exists(candidate) for candidate in candidates)


def run(
    command: Sequence[str],
    cwd: Optional[str] = None,
    capture: bool = True,
    check: bool = False,
    env: Optional[Dict[str, str]] = None,
) -> subprocess.CompletedProcess:
    """Run a command without ever invoking a shell."""
    merged_env = os.environ.copy()
    if env:
        merged_env.update(env)
    proc = subprocess.run(
        list(command),
        cwd=cwd,
        text=True,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.PIPE if capture else None,
        env=merged_env,
    )
    if check and proc.returncode != 0:
        detail = (proc.stderr or proc.stdout or "").strip()
        raise RuntimeError(
            "command failed ({0}): {1}{2}".format(
                proc.returncode, " ".join(command), "\n" + detail if detail else ""
            )
        )
    return proc


def command_output(command: Sequence[str], cwd: Optional[str] = None) -> str:
    try:
        proc = run(command, cwd=cwd)
    except (OSError, ValueError):
        return ""
    if proc.returncode != 0:
        return ""
    return (proc.stdout or "").strip()


def read_json(path: str, default: Any = None) -> Any:
    try:
        with open(path, "r", encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, ValueError):
        return default


def write_json(path: str, value: Any) -> None:
    ensure_dir(os.path.dirname(path))
    fd, temporary = tempfile.mkstemp(dir=os.path.dirname(path), prefix=".dotbat-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(value, handle, indent=2, sort_keys=True)
            handle.write("\n")
        os.replace(temporary, path)
    except BaseException:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        raise


def write_text(path: str, text: str) -> None:
    """Atomically write a text file, creating parent directories."""
    parent = os.path.dirname(path)
    ensure_dir(parent)
    fd, temporary = tempfile.mkstemp(dir=parent, prefix=".dotbat-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(text)
        os.replace(temporary, path)
    except BaseException:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        raise


def is_tty() -> bool:
    return sys.stdout.isatty()


def supports_color() -> bool:
    if os.environ.get("NO_COLOR"):
        return False
    if os.environ.get("DOTBAT_FORCE_COLOR") or os.environ.get("ORRERY_FORCE_COLOR"):
        return True
    return is_tty()


class Style:
    """Truecolor palette. Colours disappear automatically when not a TTY."""

    PALETTE = {
        "graphite": "18,16,26",
        "violet": "139,124,246",
        "lavender": "196,181,253",
        "silver": "201,199,212",
        "muted": "107,104,128",
        "ultraviolet": "167,139,250",
        "green": "134,239,172",
        "yellow": "253,224,171",
        "red": "252,165,165",
        "white": "238,236,248",
    }

    def __init__(self, enabled: Optional[bool] = None):
        self.enabled = supports_color() if enabled is None else enabled

    def paint(self, text: str, color: str = "silver", bold: bool = False, dim: bool = False) -> str:
        if not self.enabled:
            return text
        rgb = self.PALETTE.get(color, self.PALETTE["silver"])
        codes = ["38;2;" + rgb.replace(",", ";")]
        if bold:
            codes.append("1")
        if dim:
            codes.append("2")
        return "\x1b[" + ";".join(codes) + "m" + text + "\x1b[0m"

    def bold(self, text: str) -> str:
        return self.paint(text, "white", bold=True)

    def ok(self, text: str) -> str:
        return self.paint(text, "green", bold=True)

    def warn(self, text: str) -> str:
        return self.paint(text, "yellow", bold=True)

    def fail(self, text: str) -> str:
        return self.paint(text, "red", bold=True)

    def muted(self, text: str) -> str:
        return self.paint(text, "muted")

    def accent(self, text: str) -> str:
        return self.paint(text, "violet", bold=True)

    def heading(self, text: str) -> str:
        return self.paint(text, "lavender", bold=True)


STYLE = Style()


def say(message: str = "") -> None:
    print(message)


def step(message: str) -> None:
    print(STYLE.paint("  ◆ ", "violet", bold=True) + STYLE.paint(message, "white"))


def ok(message: str) -> None:
    print(STYLE.ok("  ✓ ") + message)


def warn(message: str) -> None:
    print(STYLE.warn("  ! ") + message)


def fail(message: str) -> None:
    print(STYLE.fail("  × ") + message)


def info(message: str) -> None:
    print(STYLE.muted("  · ") + message)


def rule(width: int = 66) -> None:
    print(STYLE.muted("─" * width))


def plural(count: int, singular: str, plural_form: Optional[str] = None) -> str:
    word = singular if count == 1 else (plural_form or singular + "s")
    return "{0} {1}".format(count, word)


def truncate(text: str, width: int) -> str:
    if len(text) <= width:
        return text
    if width <= 1:
        return text[:width]
    return text[: width - 1] + "…"


def display_path(path: str) -> str:
    home_dir = home()
    if path == home_dir:
        return "~"
    if path.startswith(home_dir + os.sep):
        return "~" + path[len(home_dir):]
    return path


def prompt_yes(question: str, default: bool = False) -> bool:
    """Ask on the controlling terminal, never on a piped stdin."""
    suffix = " [Y/n] " if default else " [y/N] "
    try:
        with open("/dev/tty", "r+") as tty:
            tty.write(STYLE.heading(question + suffix))
            tty.flush()
            answer = tty.readline().strip().lower()
    except (OSError, AttributeError):
        if not sys.stdin.isatty():
            return False
        try:
            answer = input(question + suffix).strip().lower()
        except EOFError:
            return False
    if not answer:
        return default
    return answer in ("y", "yes")


def print_table(headers: Iterable[str], rows: Iterable[Sequence[str]], indent: str = "  ") -> None:
    rows = [list(row) for row in rows]
    headers = list(headers)
    widths = [len(header) for header in headers]
    for row in rows:
        for index, cell in enumerate(row):
            widths[index] = max(widths[index], len(_visible(cell)))
    header_line = indent + "  ".join(_pad(header, widths[i]) for i, header in enumerate(headers))
    print(STYLE.heading(header_line))
    print(STYLE.muted(indent + "  ".join("─" * width for width in widths)))
    for row in rows:
        print(indent + "  ".join(_pad(cell, widths[i]) for i, cell in enumerate(row)))


def _visible(text: str) -> str:
    """Strip ANSI sequences for width calculations."""
    out = []
    index = 0
    while index < len(text):
        if text[index] == "\x1b" and index + 1 < len(text) and text[index + 1] == "[":
            index += 2
            while index < len(text) and text[index] not in "mK":
                index += 1
            index += 1
            continue
        out.append(text[index])
        index += 1
    return "".join(out)


def _pad(text: str, width: int) -> str:
    visible = len(_visible(text))
    return text + " " * max(0, width - visible)
