"""Filesystem locations and persisted installation state."""

from __future__ import annotations

import os
import time
from typing import Any, Dict, Optional

from .util import data_home, ensure_dir, home, read_json, repo_root, state_home, write_json


class Paths:
    def __init__(self) -> None:
        self.home = home()
        self.repo = repo_root()
        self.config_dir = os.path.join(
            os.environ.get("XDG_CONFIG_HOME", os.path.join(self.home, ".config")), "orrery"
        )
        # Explicit ORRERY_STATE_HOME is the state root itself; XDG_STATE_HOME is
        # a base directory and Orrery adds its own namespace.
        base_state = os.environ.get("ORRERY_STATE_HOME")
        if not base_state:
            xdg_state = os.environ.get("XDG_STATE_HOME")
            if xdg_state:
                base_state = os.path.join(os.path.expanduser(xdg_state), "orrery")
            else:
                base_state = os.path.join(state_home(), "orrery")
        self.state_dir = os.path.abspath(os.path.expanduser(base_state))
        self.logs_dir = os.path.join(self.state_dir, "logs")
        self.backups_dir = os.path.join(self.state_dir, "backups")
        self.state_file = os.path.join(self.state_dir, "state.json")
        self.bin_dir = os.path.join(os.environ.get("ORRERY_BIN_DIR") or os.path.join(home(), ".local", "bin"))
        self.local_data = data_home()

    def ensure(self) -> "Paths":
        for path in (self.state_dir, self.logs_dir, self.backups_dir, self.config_dir):
            ensure_dir(path)
        return self

    def user_config(self) -> str:
        return os.environ.get("ORRERY_CONFIG") or os.path.join(self.config_dir, "orrery.toml")

    def log_file(self, name: str = "orrery") -> str:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        return os.path.join(self.logs_dir, "{0}-{1}.log".format(name, stamp))


def load_state(paths: Optional[Paths] = None) -> Dict[str, Any]:
    paths = paths or Paths()
    return read_json(paths.state_file, {}) or {}


def save_state(state: Dict[str, Any], paths: Optional[Paths] = None) -> None:
    paths = paths or Paths()
    write_json(paths.state_file, state)
