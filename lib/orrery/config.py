"""Configuration loading, layered profiles, validation and application selection."""

from __future__ import annotations

import copy
import os
import re
from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Tuple

from . import toml
from .util import config_home, expand, home, repo_root

SCHEMA_VERSION = 1
TIERS = ("minimal", "standard", "full")
CHAIN = {
    "minimal": ("minimal",),
    "standard": ("minimal", "standard"),
    "full": ("minimal", "standard", "full"),
}
APP_KINDS = ("formula", "cask", "npm", "manual")
THEMES = ("bat-midnight", "bat-ultraviolet", "bat-ice")
NVIM_PROFILES = ("dotbat", "orrery", "lazyvim")
AGENTS = ("opencode", "pi", "codex", "claude", "gemini", "hermes", "cursor")
DEVELOPMENT_KEYS = ("python", "node", "lua", "luau", "pytorch")


class ConfigError(ValueError):
    def __init__(self, errors: List[str]):
        self.errors = errors
        super().__init__("\n".join(errors))


@dataclass
class App:
    name: str
    kind: str
    package: str = ""
    command: str = ""
    app_path: str = ""
    detect_paths: Tuple[str, ...] = ()
    tiers: Tuple[str, ...] = ()
    category: str = ""
    description: str = ""
    url: str = ""
    note: str = ""
    ignore_scripts: bool = False
    args: Tuple[str, ...] = ()
    synonyms: Tuple[str, ...] = ()

    @property
    def install_command(self) -> str:
        if self.kind == "formula":
            return "brew install {0}".format(self.package)
        if self.kind == "cask":
            return "brew install --cask {0}".format(self.package)
        if self.kind == "npm":
            flags = " --ignore-scripts" if self.ignore_scripts else ""
            return "npm install -g{0} {1}".format(flags, self.package)
        return "Manual installation"


@dataclass
class Selection:
    app: App
    enabled: bool

    @property
    def name(self) -> str:
        return self.app.name


@dataclass
class Config:
    data: Dict[str, Any]
    apps: List[App]
    selections: List[Selection]
    sources: List[str] = field(default_factory=list)

    # -- identity ----------------------------------------------------------
    @property
    def profile(self) -> Dict[str, Any]:
        return self.data.get("profile", {})

    @property
    def profile_name(self) -> str:
        return str(self.profile.get("name") or ".Bat")

    @property
    def tier(self) -> str:
        return str(self.profile.get("tier") or "standard")

    @property
    def theme(self) -> str:
        return str(self.data.get("appearance", {}).get("theme") or "bat-midnight")

    @property
    def welcome(self) -> bool:
        return bool(self.data.get("appearance", {}).get("welcome", True))

    @property
    def nvim_profile(self) -> str:
        return str(self.data.get("editor", {}).get("nvim_profile") or "dotbat")

    @property
    def agent(self) -> str:
        return str(self.data.get("editor", {}).get("agent") or "opencode")

    @property
    def visual_editor(self) -> str:
        return str(self.data.get("editor", {}).get("visual") or "cursor")

    @property
    def projects(self) -> List[str]:
        return [expand(p) for p in self.data.get("paths", {}).get("projects", [])]

    @property
    def enabled_apps(self) -> List[App]:
        return [selection.app for selection in self.selections if selection.enabled]

    @property
    def disabled_apps(self) -> List[App]:
        return [selection.app for selection in self.selections if not selection.enabled]

    def app(self, name: str) -> Optional[App]:
        for app in self.apps:
            if name == app.name or name in app.synonyms:
                return app
        return None

    def enabled(self, name: str) -> bool:
        app = self.app(name)
        if not app:
            return False
        for selection in self.selections:
            if selection.app.name == app.name:
                return selection.enabled
        return False

    def to_dict(self) -> Dict[str, Any]:
        return {
            "profile": {
                "name": self.profile_name,
                "tier": self.tier,
                "architecture": self.profile.get("architecture", "arm64"),
                "shell": self.profile.get("shell", "zsh"),
            },
            "theme": self.theme,
            "editor": {
                "nvim_profile": self.nvim_profile,
                "agent": self.agent,
                "visual": self.visual_editor,
            },
            "projects": self.projects,
            "applications": {s.app.name: s.enabled for s in self.selections},
            "sources": self.sources,
        }


# ---------------------------------------------------------------------------
# Loading
# ---------------------------------------------------------------------------

def catalog_path(root: Optional[str] = None) -> str:
    return os.path.join(root or repo_root(), "config", "applications.toml")


def defaults_path(root: Optional[str] = None) -> str:
    modern = os.path.join(root or repo_root(), "config", "dotbat.toml")
    if os.path.isfile(modern):
        return modern
    # Legacy checkouts shipped `config/orrery.toml`.
    return os.path.join(root or repo_root(), "config", "orrery.toml")


def user_config_path() -> str:
    override = os.environ.get("DOTBAT_CONFIG") or os.environ.get("ORRERY_CONFIG")
    if override:
        return expand(override)
    base = config_home()
    # Prefer an existing config file in either location (see state.py).
    for candidate in (
        os.path.join(base, "dotbat", "dotbat.toml"),
        os.path.join(base, "orrery", "orrery.toml"),
        os.path.join(base, "dotbat", "orrery.toml"),
        os.path.join(base, "orrery", "dotbat.toml"),
    ):
        if os.path.exists(candidate):
            return candidate
    legacy_dir = os.path.join(base, "orrery")
    modern_dir = os.path.join(base, "dotbat")
    config_dir = (
        legacy_dir
        if os.path.exists(os.path.join(legacy_dir, "orrery.toml"))
        and not os.path.exists(os.path.join(modern_dir, "dotbat.toml"))
        else modern_dir
    )
    return os.path.join(config_dir, "dotbat.toml")


def profile_path(name: str, root: Optional[str] = None) -> str:
    return os.path.join(root or repo_root(), "config", "profiles", name + ".toml")


def load(
    root: Optional[str] = None,
    profile: Optional[str] = None,
    user_path: Optional[str] = None,
) -> Config:
    root = root or repo_root()
    sources: List[str] = []

    base_path = defaults_path(root)
    catalog_file = catalog_path(root)
    if not os.path.isfile(base_path):
        raise ConfigError(["Missing default configuration: {0}".format(base_path)])
    if not os.path.isfile(catalog_file):
        raise ConfigError(["Missing application catalog: {0}".format(catalog_file)])

    data = _load_file(base_path)
    sources.append(base_path)

    # A named profile supplies a tier and optional application overrides.
    requested_profile = profile or str(data.get("profile", {}).get("tier") or "standard")
    if requested_profile not in TIERS:
        # A profile file may use a friendly name; the tier still has to be valid.
        requested_profile = str(data.get("profile", {}).get("tier") or "standard")
    profile_file = profile_path(requested_profile, root)
    profile_data: Dict[str, Any] = {}
    if os.path.isfile(profile_file):
        profile_data = _load_file(profile_file)
        sources.append(profile_file)

    override_path = expand(user_path) if user_path else user_config_path()

    if profile_data:
        data = deep_merge(data, {"profile": {"tier": requested_profile}})
        if "applications" in profile_data:
            data = deep_merge(data, {"applications": profile_data["applications"]})
        if "development" in profile_data:
            data = deep_merge(data, {"development": profile_data["development"]})

    # Personal overrides always win, including over a selected profile.
    if os.path.isfile(override_path):
        override = _load_file(override_path)
        data = deep_merge(data, override)
        sources.append(override_path)

    errors: List[str] = []
    _validate_shape(data, errors)
    apps = _load_catalog(catalog_file, errors)
    if errors:
        raise ConfigError(errors)

    selections = _resolve(data, apps)
    return Config(data=data, apps=apps, selections=selections, sources=sources)


def _load_file(path: str) -> Dict[str, Any]:
    try:
        value = toml.load(path)
    except toml.TomlError as exc:
        raise ConfigError(["{0}: {1}".format(path, exc)])
    except OSError as exc:
        raise ConfigError(["{0}: {1}".format(path, exc.strerror or exc)])
    if not isinstance(value, dict):
        raise ConfigError(["{0}: top level must be a table".format(path)])
    return value


def deep_merge(base: Dict[str, Any], overlay: Dict[str, Any]) -> Dict[str, Any]:
    result = copy.deepcopy(base)
    for key, value in overlay.items():
        if isinstance(value, dict) and isinstance(result.get(key), dict):
            result[key] = deep_merge(result[key], value)
        else:
            result[key] = copy.deepcopy(value)
    return result


# ---------------------------------------------------------------------------
# Validation
# ---------------------------------------------------------------------------

def _validate_shape(data: Dict[str, Any], errors: List[str]) -> None:
    if data.get("schema_version") != SCHEMA_VERSION:
        errors.append("schema_version must be {0}".format(SCHEMA_VERSION))

    profile = data.get("profile")
    if not isinstance(profile, dict):
        errors.append("[profile] must be a table")
        profile = {}
    for key in ("name", "tier", "architecture", "shell"):
        if key in profile and not isinstance(profile[key], str):
            errors.append("profile.{0} must be a string".format(key))
    tier = profile.get("tier", "standard")
    if tier not in TIERS:
        errors.append("profile.tier must be one of: {0}".format(", ".join(TIERS)))
    architecture = profile.get("architecture", "arm64")
    if architecture not in ("arm64", "x86_64"):
        errors.append("profile.architecture must be arm64 or x86_64")
    shell = profile.get("shell", "zsh")
    if shell != "zsh":
        errors.append("profile.shell must be zsh (Orrery does not manage other shells)")

    applications = data.get("applications", {})
    if not isinstance(applications, dict):
        errors.append("[applications] must be a table")
    else:
        for name, value in applications.items():
            if not isinstance(value, bool):
                errors.append("applications.{0} must be true or false".format(name))

    development = data.get("development", {})
    if not isinstance(development, dict):
        errors.append("[development] must be a table")
    else:
        for name, value in development.items():
            if name not in DEVELOPMENT_KEYS:
                errors.append("development.{0} is not a known option ({1})".format(
                    name, ", ".join(DEVELOPMENT_KEYS)))
            elif not isinstance(value, bool):
                errors.append("development.{0} must be true or false".format(name))

    appearance = data.get("appearance", {})
    if not isinstance(appearance, dict):
        errors.append("[appearance] must be a table")
    else:
        theme = appearance.get("theme", "bat-midnight")
        if theme not in THEMES:
            errors.append("appearance.theme must be one of: {0}".format(", ".join(THEMES)))
        for key in ("welcome", "nerd_fonts", "banner", "system_info"):
            if key in appearance and not isinstance(appearance[key], bool):
                errors.append("appearance.{0} must be true or false".format(key))
        if "banner_color" in appearance and appearance["banner_color"] not in (
            "auto", "truecolor", "256", "ansi", "mono"
        ):
            errors.append(
                "appearance.banner_color must be one of: auto, truecolor, 256, ansi, mono"
            )
        if "banner_seed" in appearance:
            seed = appearance["banner_seed"]
            if not isinstance(seed, int) or isinstance(seed, bool) or seed < 0:
                errors.append(
                    "appearance.banner_seed must be a non-negative integer (0 chooses randomly)"
                )

    paths = data.get("paths", {})
    if not isinstance(paths, dict):
        errors.append("[paths] must be a table")
    elif not isinstance(paths.get("projects", []), list) or not all(
        isinstance(item, str) for item in paths.get("projects", [])
    ):
        errors.append("paths.projects must be an array of directory paths")

    editor = data.get("editor", {})
    if not isinstance(editor, dict):
        errors.append("[editor] must be a table")
    else:
        if editor.get("nvim_profile", "dotbat") not in NVIM_PROFILES:
            errors.append("editor.nvim_profile must be one of: {0}".format(", ".join(NVIM_PROFILES)))
        if editor.get("agent", "opencode") not in AGENTS:
            errors.append("editor.agent must be one of: {0}".format(", ".join(AGENTS)))
        if "visual" in editor and not isinstance(editor["visual"], str):
            errors.append("editor.visual must be a string")

    install = data.get("install", {})
    if not isinstance(install, dict):
        errors.append("[install] must be a table")
    else:
        for key in ("tmux_plugins", "shell_block"):
            if key in install and not isinstance(install[key], bool):
                errors.append("install.{0} must be true or false".format(key))
        retention = install.get("backup_retention_days", 0)
        if not isinstance(retention, int) or retention < 0:
            errors.append("install.backup_retention_days must be a non-negative integer")


def _load_catalog(path: str, errors: List[str]) -> List[App]:
    try:
        document = toml.load(path)
    except (toml.TomlError, OSError) as exc:
        errors.append("{0}: {1}".format(path, exc))
        return []
    entries = document.get("app")
    if not isinstance(entries, list) or not entries:
        errors.append("{0}: expected at least one [[app]] entry".format(path))
        return []
    apps: List[App] = []
    seen = set()
    for index, entry in enumerate(entries, start=1):
        if not isinstance(entry, dict):
            errors.append("applications.toml: app #{0} must be a table".format(index))
            continue
        name = entry.get("name")
        if not isinstance(name, str) or not re.match(r"^[a-z0-9][a-z0-9-]*$", name):
            errors.append("applications.toml: app #{0} has an invalid name".format(index))
            continue
        if name in seen:
            errors.append("applications.toml: duplicate app {0!r}".format(name))
            continue
        seen.add(name)
        kind = entry.get("kind")
        if kind not in APP_KINDS:
            errors.append("applications.toml: {0}.kind must be one of: {1}".format(
                name, ", ".join(APP_KINDS)))
            continue
        package = entry.get("package", "")
        if kind != "manual" and not package:
            errors.append("applications.toml: {0}.package is required for {1}".format(name, kind))
        tiers = entry.get("tiers", [])
        if not isinstance(tiers, list) or any(item not in TIERS for item in tiers):
            errors.append("applications.toml: {0}.tiers must only contain {1}".format(
                name, ", ".join(TIERS)))
            tiers = []
        args = entry.get("args", [])
        if not isinstance(args, list) or not all(isinstance(item, str) for item in args):
            errors.append("applications.toml: {0}.args must be an array of strings".format(name))
            args = []
        synonyms = entry.get("synonyms", [])
        if not isinstance(synonyms, list) or not all(isinstance(item, str) for item in synonyms):
            synonyms = []
        detect_paths = entry.get("detect_paths", [])
        if not isinstance(detect_paths, list) or not all(
            isinstance(item, str) for item in detect_paths
        ):
            errors.append("applications.toml: {0}.detect_paths must be an array of strings".format(name))
            detect_paths = []
        apps.append(
            App(
                name=name,
                kind=kind,
                package=str(package),
                command=str(entry.get("command", "")),
                app_path=str(entry.get("app_path", "")),
                detect_paths=tuple(detect_paths),
                tiers=tuple(tiers),
                category=str(entry.get("category", "Tools")),
                description=str(entry.get("description", "")),
                url=str(entry.get("url", "")),
                note=str(entry.get("note", "")),
                ignore_scripts=bool(entry.get("ignore_scripts", False)),
                args=tuple(args),
                synonyms=tuple(synonyms),
            )
        )
    return apps


def _resolve(data: Dict[str, Any], apps: List[App]) -> List[Selection]:
    tier = str(data.get("profile", {}).get("tier", "standard"))
    chain = CHAIN[tier]
    overrides = data.get("applications", {})
    development = data.get("development", {})
    dev_map = {"python": "python", "node": "node", "lua": "lua", "luau": "luau"}

    known = {app.name for app in apps} | {alias for app in apps for alias in app.synonyms}
    for name in overrides:
        if name not in known:
            raise ConfigError([
                "applications.{0} is not in the catalog. Run 'dotbat apps --all' to list names.".format(name)
            ])
    for key, name in dev_map.items():
        if key in development and name not in known:
            raise ConfigError(["development.{0} has no matching catalog application".format(key)])

    resolved: Dict[str, bool] = {}
    for app in apps:
        enabled = any(item in chain for item in app.tiers)
        resolved[app.name] = enabled

    for key, name in dev_map.items():
        if key in development:
            resolved[name] = bool(development[key])

    for name, value in overrides.items():
        app = next((candidate for candidate in apps if name == candidate.name or name in candidate.synonyms), None)
        if app:
            resolved[app.name] = bool(value)

    return [Selection(app=app, enabled=resolved.get(app.name, False)) for app in apps]
