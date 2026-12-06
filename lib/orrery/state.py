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
        # New installations live under `dotbat`. An existing `orrery` config
        # directory keeps winning so upgrades never strand user settings.
        config_base = os.environ.get("XDG_CONFIG_HOME", os.path.join(self.home, ".config"))
        legacy_config = os.path.join(config_base, "orrery")
        modern_config = os.path.join(config_base, "dotbat")
        if os.path.isdir(legacy_config) and not os.path.isdir(modern_config):
            self.config_dir = legacy_config
        else:
            self.config_dir = modern_config
        # Explicit DOTBAT_STATE_HOME/ORRERY_STATE_HOME is the state root
        # itself; XDG_STATE_HOME is a base directory and .Bat adds its own
        # namespace, keeping a legacy `orrery` tree when it already exists.
        base_state = os.environ.get("DOTBAT_STATE_HOME") or os.environ.get("ORRERY_STATE_HOME")
        if not base_state:
            xdg_state = os.environ.get("XDG_STATE_HOME")
            state_base = os.path.expanduser(xdg_state) if xdg_state else state_home()
            if os.path.isdir(os.path.join(state_base, "orrery")) and not os.path.isdir(
                os.path.join(state_base, "dotbat")
            ):
                base_state = os.path.join(state_base, "orrery")
            else:
                base_state = os.path.join(state_base, "dotbat")
        self.state_dir = os.path.abspath(os.path.expanduser(base_state))
        self.logs_dir = os.path.join(self.state_dir, "logs")
        self.backups_dir = os.path.join(self.state_dir, "backups")
        self.state_file = os.path.join(self.state_dir, "state.json")
        self.bin_dir = os.path.join(
            os.environ.get("DOTBAT_BIN_DIR") or os.environ.get("ORRERY_BIN_DIR") or os.path.join(home(), ".local", "bin")
        )
        self.local_data = data_home()

    def ensure(self) -> "Paths":
        for path in (self.state_dir, self.logs_dir, self.backups_dir, self.config_dir):
            ensure_dir(path)
        return self

    def user_config(self) -> str:
        override = os.environ.get("DOTBAT_CONFIG") or os.environ.get("ORRERY_CONFIG")
        if override:
            return os.path.abspath(os.path.expanduser(override))
        modern = os.path.join(self.config_dir, "dotbat.toml")
        legacy = os.path.join(self.config_dir, "orrery.toml")
        if not os.path.exists(modern) and os.path.exists(legacy):
            return legacy
        return modern

    def log_file(self, name: str = "dotbat") -> str:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        return os.path.join(self.logs_dir, "{0}-{1}.log".format(name, stamp))


def load_state(paths: Optional[Paths] = None) -> Dict[str, Any]:
    paths = paths or Paths()
    return read_json(paths.state_file, {}) or {}


def save_state(state: Dict[str, Any], paths: Optional[Paths] = None) -> None:
    paths = paths or Paths()
    write_json(paths.state_file, state)
