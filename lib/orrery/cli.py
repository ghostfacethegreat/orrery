"""Orrery command-line interface."""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from typing import List, Optional

from . import __version__
from .backup import find_backup, list_backups, restore
from .brew import Brew, is_installed
from .config import ConfigError, load
from .doctor import run_doctor
from .installer import install
from .state import Paths
from .util import STYLE, display_path, fail, info, ok, print_table, rule, say, warn


def main(argv: Optional[List[str]] = None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    parser = _parser()
    args = parser.parse_args(argv)
    try:
        return args.func(args)
    except ConfigError as exc:
        fail("Configuration error:")
        for err in exc.errors:
            info("- {0}".format(err))
        return 2
    except KeyboardInterrupt:
        warn("Interrupted")
        return 130
    except Exception as exc:
        fail(str(exc))
        return 1


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="orrery", description="Orrery — personal macOS workstation")
    parser.add_argument("--version", action="version", version="orrery " + __version__)
    sub = parser.add_subparsers(dest="command")

    p_install = sub.add_parser("install", help="Install or reconcile the workstation")
    _add_install_flags(p_install)
    p_install.set_defaults(func=cmd_install)

    p_doctor = sub.add_parser("doctor", help="Check environment and configuration")
    p_doctor.set_defaults(func=cmd_doctor)

    p_update = sub.add_parser("update", help="Pull latest Orrery and reconcile")
    p_update.add_argument("--dry-run", action="store_true")
    p_update.set_defaults(func=cmd_update)

    p_config = sub.add_parser("config", help="Show or validate configuration")
    p_config.add_argument("--show", action="store_true", help="Show resolved config")
    p_config.add_argument("--validate", action="store_true", help="Validate config")
    p_config.add_argument("--path", action="store_true", help="Print user config path")
    p_config.add_argument("--edit", action="store_true", help="Open user config in $EDITOR")
    p_config.set_defaults(func=cmd_config)

    p_apps = sub.add_parser("apps", help="List applications and status")
    p_apps.add_argument("--all", action="store_true", help="Include disabled apps")
    p_apps.add_argument("--json", action="store_true", help="Print JSON")
    p_apps.set_defaults(func=cmd_apps)

    p_projects = sub.add_parser("projects", help="List project directories")
    p_projects.add_argument("--path", action="store_true", help="Print paths only")
    p_projects.set_defaults(func=cmd_projects)

    p_open = sub.add_parser("open", help="Open a project or path")
    p_open.add_argument("target", nargs="?", help="Project name or path")
    p_open.add_argument("--editor", default=None, help="Override editor command")
    p_open.set_defaults(func=cmd_open)

    p_new = sub.add_parser("new", help="Create a project directory")
    p_new.add_argument("name", help="Project name")
    p_new.add_argument("--base", default=None, help="Base directory (default: first configured project dir)")
    p_new.set_defaults(func=cmd_new)

    p_backups = sub.add_parser("backups", help="List backups")
    p_backups.set_defaults(func=cmd_backups)

    p_restore = sub.add_parser("restore", help="Restore a backup by id")
    p_restore.add_argument("id", help="Backup id from `orrery backups`")
    p_restore.add_argument("--dry-run", action="store_true")
    p_restore.set_defaults(func=cmd_restore)

    parser.set_defaults(func=cmd_default)
    return parser


def _add_install_flags(parser: argparse.ArgumentParser) -> None:
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--minimal", action="store_const", const="minimal", dest="tier")
    mode.add_argument("--standard", action="store_const", const="standard", dest="tier")
    mode.add_argument("--full", action="store_const", const="full", dest="tier")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--install-homebrew", action="store_true")
    parser.add_argument("--yes", "-y", action="store_true", help="Accept prompts")


def cmd_default(args: argparse.Namespace) -> int:
    say()
    say(STYLE.heading("Orrery") + STYLE.muted("  " + __version__))
    say(STYLE.muted("  Your tools. Your workflow. Your universe."))
    say()
    rows = [
        ("orrery doctor", "Check your environment"),
        ("orrery install", "Install or reconcile apps and dotfiles"),
        ("orrery update", "Pull latest Orrery and reconcile"),
        ("orrery config --show", "Inspect resolved configuration"),
        ("orrery apps", "Show application status"),
        ("orrery projects", "List configured projects"),
        ("orrery open <name>", "Open a project in your editor"),
    ]
    for cmd, desc in rows:
        say("  {0:<24} {1}".format(STYLE.accent(cmd), desc))
    say()
    return 0


def cmd_install(args: argparse.Namespace) -> int:
    return install(
        tier=getattr(args, "tier", None),
        dry_run=getattr(args, "dry_run", False),
        install_homebrew=getattr(args, "install_homebrew", False),
        yes=getattr(args, "yes", False),
    )


def cmd_doctor(args: argparse.Namespace) -> int:
    return run_doctor()


def cmd_update(args: argparse.Namespace) -> int:
    paths = Paths()
    if not os.path.isdir(os.path.join(paths.repo, ".git")):
        fail("{0} is not a git repository".format(display_path(paths.repo)))
        return 1
    say(STYLE.heading("Updating Orrery"))
    if args.dry_run:
        info("Would run: git -C {0} pull --ff-only".format(paths.repo))
    else:
        proc = subprocess.run(["git", "-C", paths.repo, "pull", "--ff-only"])
        if proc.returncode != 0:
            fail("git pull failed")
            return proc.returncode
        ok("Repository updated")
    return install(dry_run=args.dry_run)


def cmd_config(args: argparse.Namespace) -> int:
    paths = Paths()
    cfg = load(root=paths.repo)
    if args.path:
        print(paths.user_config())
        return 0
    if args.edit:
        editor = os.environ.get("VISUAL") or os.environ.get("EDITOR") or "vi"
        os.execvp(editor, [editor, paths.user_config()])
    if args.validate or not args.show:
        ok("Configuration is valid")
        info("Sources: {0}".format(", ".join(display_path(s) for s in cfg.sources)))
        if not args.show:
            return 0
    data = cfg.to_dict()
    import json

    print(json.dumps(data, indent=2, sort_keys=True))
    return 0


def cmd_apps(args: argparse.Namespace) -> int:
    cfg = load()
    brew = Brew()
    rows = []
    for sel in cfg.selections:
        if not args.all and not sel.enabled:
            continue
        present = is_installed(sel.app, brew)
        status = "present" if present else ("missing" if sel.enabled else "off")
        rows.append([sel.app.name, sel.app.category, "on" if sel.enabled else "off", status, sel.app.description])
    if args.json:
        import json

        payload = [{"name": r[0], "category": r[1], "enabled": r[2] == "on", "status": r[3], "description": r[4]} for r in rows]
        print(json.dumps(payload, indent=2))
        return 0
    print_table(["NAME", "CATEGORY", "ENABLED", "STATUS", "DESCRIPTION"], rows)
    return 0


def cmd_projects(args: argparse.Namespace) -> int:
    cfg = load()
    seen = set()
    projects = []
    for base in cfg.projects:
        if not os.path.isdir(base):
            continue
        for name in sorted(os.listdir(base)):
            if name.startswith("."):
                continue
            path = os.path.join(base, name)
            if not os.path.isdir(path):
                continue
            real = os.path.realpath(path)
            if real in seen:
                continue
            seen.add(real)
            projects.append(path)
    if args.path:
        for path in projects:
            print(path)
        return 0
    if not projects:
        warn("No projects found in configured directories")
        for base in cfg.projects:
            info(display_path(base))
        return 0
    for path in projects:
        say("  {0} {1}".format(STYLE.accent("◆"), display_path(path)))
    return 0


def cmd_open(args: argparse.Namespace) -> int:
    cfg = load()
    target = args.target
    if not target:
        fail("Usage: orrery open <name-or-path>")
        return 2
    candidate = os.path.abspath(os.path.expanduser(target))
    if not os.path.exists(candidate):
        # Resolve by basename in configured project dirs.
        matches = []
        for base in cfg.projects:
            if not os.path.isdir(base):
                continue
            path = os.path.join(base, target)
            if os.path.exists(path):
                matches.append(path)
        if not matches:
            fail("No project found: {0}".format(target))
            return 1
        candidate = matches[0]
    editor = args.editor or cfg.visual_editor or os.environ.get("VISUAL") or os.environ.get("EDITOR") or "open"
    if shutil_which(editor):
        os.execvp(editor, [editor, candidate])
    # macOS open fallback
    os.execvp("open", ["open", candidate])


def shutil_which(cmd: str) -> bool:
    from shutil import which

    return bool(which(cmd))


def cmd_new(args: argparse.Namespace) -> int:
    cfg = load()
    base = os.path.abspath(os.path.expanduser(args.base)) if args.base else (cfg.projects[0] if cfg.projects else os.path.expanduser("~/Projects"))
    path = os.path.join(base, args.name)
    if os.path.exists(path):
        warn("Already exists: {0}".format(display_path(path)))
        print(path)
        return 0
    os.makedirs(path, exist_ok=False)
    ok("Created {0}".format(display_path(path)))
    print(path)
    return 0


def cmd_backups(args: argparse.Namespace) -> int:
    paths = Paths()
    backups = list_backups(paths)
    if not backups:
        warn("No backups found")
        return 0
    rows = []
    for manifest in backups:
        rows.append([manifest.get("id", ""), manifest.get("created", ""), manifest.get("note", ""), str(len(manifest.get("entries", [])))])
    print_table(["ID", "CREATED", "NOTE", "ENTRIES"], rows)
    return 0


def cmd_restore(args: argparse.Namespace) -> int:
    paths = Paths()
    manifest = find_backup(paths, args.id)
    if not manifest:
        fail("Backup not found: {0}".format(args.id))
        return 1
    actions = restore(paths, args.id, dry_run=args.dry_run)
    for action in actions:
        info(action)
    ok("Restore {0}".format("dry run complete" if args.dry_run else "complete"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
