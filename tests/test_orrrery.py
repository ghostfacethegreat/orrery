"""Orrery test suite.

Run with: python3 -m unittest discover -s tests -v
Every test uses temporary HOME/config/state directories; no real dotfiles are
touched and no packages are installed.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIB = ROOT / "lib"
sys.path.insert(0, str(LIB))

from orrery import __version__, config as config_module, toml  # noqa: E402
from orrery.backup import BackupSession, apply_shell_block, link_path, remove_shell_block  # noqa: E402
from orrery.state import Paths  # noqa: E402
from orrery.util import Style  # noqa: E402


class TempHome(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="orrery-test-")
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name) / "home"
        self.config_home = Path(self.tmp.name) / "config"
        self.state_home = Path(self.tmp.name) / "state"
        self.bin_dir = Path(self.tmp.name) / "bin"
        for path in (self.home, self.config_home, self.state_home, self.bin_dir):
            path.mkdir(parents=True, exist_ok=True)
        self.env = {
            "HOME": str(self.home),
            "XDG_CONFIG_HOME": str(self.config_home),
            "XDG_STATE_HOME": str(self.state_home),
            "ORRERY_BIN_DIR": str(self.bin_dir),
            "ORRERY_ROOT": str(ROOT),
            "PYTHONPATH": str(LIB),
            "NO_COLOR": "1",
        }
        self._saved = {key: os.environ.get(key) for key in self.env}
        os.environ.update(self.env)
        os.environ["PATH"] = str(self.bin_dir) + os.pathsep + os.environ.get("PATH", "")

    def tearDown(self) -> None:
        for key, value in self._saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value

    def cli(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, "-m", "orrery", *args],
            cwd=str(ROOT),
            env=os.environ.copy(),
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )


class TestTomlFallback(TempHome):
    def parse(self, text: str):
        # The fallback parser is exercised directly so tests work on 3.11+ too.
        return toml._Parser(text).parse()  # type: ignore[attr-defined]

    def test_basic_types_and_comments(self):
        data = self.parse(
            "# comment\nname = \"orrery\"\ncount = 3\nratio = 1.5\nenabled = true\n"
        )
        self.assertEqual(data, {"name": "orrery", "count": 3, "ratio": 1.5, "enabled": True})

    def test_tables_arrays_arrays_of_tables_and_inline(self):
        data = self.parse(
            "[profile]\nname = 'Observatory'\n"
            "[[app]]\nname = 'git'\ntags = [\"a\", \"b\",]\n"
            "opts = { x = true, y = 2 }\n"
            "[[app]]\nname = 'gh'\n"
        )
        self.assertEqual(data["profile"]["name"], "Observatory")
        self.assertEqual(len(data["app"]), 2)
        self.assertEqual(data["app"][0]["tags"], ["a", "b"])
        self.assertEqual(data["app"][0]["opts"], {"x": True, "y": 2})

    def test_multiline_array_and_string(self):
        data = self.parse('paths = [\n  "~/Projects",\n  "~/Developer",\n]\ndoc = """\nhello\nworld\n"""\n')
        self.assertEqual(data["paths"], ["~/Projects", "~/Developer"])
        self.assertEqual(data["doc"], "hello\nworld\n")

    def test_escape_and_invalid(self):
        self.assertEqual(self.parse('x = "a\\tb\\n\\u00e9"')["x"], "a\tb\né")
        with self.assertRaises(toml.TomlError):
            self.parse("key = @unsupported")


class TestConfig(TempHome):
    def test_defaults_valid(self):
        cfg = config_module.load(root=str(ROOT), user_path=str(Path(self.tmp.name) / "missing.toml"))
        self.assertEqual(cfg.tier, "standard")
        self.assertEqual(cfg.theme, "bat-midnight")
        self.assertTrue(cfg.enabled("nushell") is False)
        self.assertGreater(len(cfg.apps), 20)
        self.assertTrue(cfg.enabled("starship"))
        self.assertTrue(cfg.enabled("uv"))
        self.assertTrue(cfg.enabled("zsh-autosuggestions"))
        self.assertTrue(cfg.enabled("zsh-syntax-highlighting"))
        self.assertTrue(cfg.enabled("rustup"))
        self.assertTrue(cfg.enabled("ghostty"))
        self.assertIsNotNone(cfg.app("goose"))
        self.assertIsNotNone(cfg.app("hermes"))
        self.assertFalse(cfg.enabled("herdr"))

    def test_tier_enables_cumulative_set(self):
        minimal = config_module.load(root=str(ROOT), profile="minimal", user_path=str(Path(self.tmp.name) / "none.toml"))
        full = config_module.load(root=str(ROOT), profile="full", user_path=str(Path(self.tmp.name) / "none.toml"))
        self.assertFalse(minimal.enabled("atuin"))
        self.assertTrue(full.enabled("atuin"))
        self.assertTrue(full.enabled("herdr"))
        self.assertTrue(full.enabled("nushell"))
        self.assertTrue(full.enabled("lua"))

    def test_user_override_wins(self):
        override = Path(self.tmp.name) / "override.toml"
        override.write_text('[applications]\nherdr = true\n[editor]\nnvim_profile = "lazyvim"\nagent = "hermes"\n')
        cfg = config_module.load(root=str(ROOT), user_path=str(override))
        self.assertTrue(cfg.enabled("herdr"))
        self.assertEqual(cfg.nvim_profile, "lazyvim")
        self.assertEqual(cfg.agent, "hermes")

    def test_rejects_unknown_app_and_bad_value(self):
        bad = Path(self.tmp.name) / "bad.toml"
        bad.write_text('[applications]\nnot_an_app = true\n')
        with self.assertRaises(config_module.ConfigError):
            config_module.load(root=str(ROOT), user_path=str(bad))
        bad.write_text('[profile]\ntier = "ultra"\n')
        with self.assertRaises(config_module.ConfigError):
            config_module.load(root=str(ROOT), user_path=str(bad))

    def test_catalog_entries_validated(self):
        bad = Path(self.tmp.name) / "bad-catalog.toml"
        shutil.copy(ROOT / "config" / "applications.toml", bad)
        text = bad.read_text().replace('kind = "formula"', 'kind = "magic"', 1)
        bad.write_text(text)
        errors = []
        apps = config_module._load_catalog(str(bad), errors)
        self.assertTrue(errors)


class TestBackup(TempHome):
    def paths(self) -> Paths:
        return Paths()

    def test_capture_link_and_manifest(self):
        paths = self.paths()
        session = BackupSession(paths, note="test")
        original = self.home / ".zshrc"
        original.write_text("export KEEP=1\n")
        session.capture(str(original))
        source = ROOT / "dotfiles" / "starship" / "starship.toml"
        destination = self.home / ".config" / "starship.toml"
        self.assertEqual(link_path(str(source), str(destination), session), "linked")
        self.assertEqual(link_path(str(source), str(destination), session), "unchanged")
        self.assertTrue(destination.is_symlink())
        backup = session.finish()
        self.assertIsNotNone(backup)
        manifest = json.loads((Path(backup) / "manifest.json").read_text())
        self.assertEqual(manifest["note"], "test")
        self.assertTrue(any(e["path"] == str(original) for e in manifest["entries"]))

    def test_shell_block_preserves_existing_content(self):
        paths = self.paths()
        session = BackupSession(paths, note="shell")
        zshrc = self.home / ".zshrc"
        zshrc.write_text("export PREEXISTING=yes\n")
        self.assertEqual(
            apply_shell_block(str(zshrc), str(ROOT / "dotfiles/zsh/dotbat.zsh"), session), "appended"
        )
        text = zshrc.read_text()
        self.assertIn("export PREEXISTING=yes", text)
        self.assertIn("# >>> dotbat initialize >>>", text)
        self.assertEqual(
            apply_shell_block(str(zshrc), str(ROOT / "dotfiles/zsh/dotbat.zsh"), session), "unchanged"
        )
        self.assertTrue(remove_shell_block(str(zshrc)))
        self.assertIn("export PREEXISTING=yes", zshrc.read_text())
        self.assertNotIn("initialize", zshrc.read_text())

    def test_legacy_shell_block_is_migrated_in_place(self):
        paths = self.paths()
        session = BackupSession(paths, note="shell")
        zshrc = self.home / ".zshrc"
        zshrc.write_text(
            "export BEFORE=1\n"
            "# >>> orrery initialize >>>\n"
            "old managed content\n"
            "# <<< orrery initialize <<<\n"
        )
        self.assertEqual(
            apply_shell_block(str(zshrc), str(ROOT / "dotfiles/zsh/dotbat.zsh"), session),
            "updated",
        )
        text = zshrc.read_text()
        self.assertIn("export BEFORE=1", text)
        self.assertIn("# >>> dotbat initialize >>>", text)
        self.assertNotIn("orrery initialize", text)
        self.assertNotIn("old managed content", text)

    def test_both_block_generations_are_removed_together(self):
        paths = self.paths()
        session = BackupSession(paths, note="shell")
        zshrc = self.home / ".zshrc"
        zshrc.write_text(
            "export KEEP=1\n"
            "# >>> dotbat initialize >>>\nnew\n# <<< dotbat initialize <<<\n"
            "# >>> orrery initialize >>>\nold\n# <<< orrery initialize <<<\n"
        )
        self.assertTrue(remove_shell_block(str(zshrc), session=session))
        text = zshrc.read_text()
        self.assertNotIn("initialize", text)
        self.assertIn("export KEEP=1", text)

    def test_shell_block_path_is_escaped(self):
        paths = self.paths()
        session = BackupSession(paths, note="shell")
        zshrc = self.home / ".zshrc"
        zshrc.write_text("export SAFE=yes\n")
        hostile = '/tmp/$(touch /tmp/pwned)"`id`/dotbat.zsh'
        apply_shell_block(str(zshrc), hostile, session)
        text = zshrc.read_text()
        self.assertIn("\\$(", text)
        self.assertIn('\\"', text)
        self.assertIn("\\`", text)
        self.assertNotIn('"/tmp/$(', text)

    def test_dry_run_changes_nothing(self):
        paths = self.paths()
        session = BackupSession(paths, note="dry", dry_run=True)
        existing = self.home / ".tmux.conf"
        existing.write_text("old\n")
        self.assertEqual(
            link_path(str(ROOT / "dotfiles/tmux/tmux.conf"), str(existing), session, dry_run=True),
            "planned",
        )
        self.assertEqual(existing.read_text(), "old\n")
        self.assertFalse(session.finish())


class TestCLI(TempHome):
    def test_help_version_and_default(self):
        version = self.cli("--version")
        self.assertEqual(version.returncode, 0)
        self.assertIn(__version__, version.stdout)
        help_proc = self.cli("--help")
        self.assertIn("doctor", help_proc.stdout)
        default = self.cli()
        self.assertEqual(default.returncode, 0)
        self.assertIn("dotbat doctor", default.stdout)

    def test_config_validate_show_and_path(self):
        valid = self.cli("config", "--validate")
        self.assertEqual(valid.returncode, 0, valid.stderr)
        self.assertIn("valid", valid.stdout)
        shown = self.cli("config", "--show")
        self.assertEqual(shown.returncode, 0, shown.stderr)
        data = json.loads(shown.stdout)
        self.assertEqual(data["profile"]["tier"], "standard")
        self.assertIn("ghostty", data["applications"])
        path = self.cli("config", "--path")
        self.assertEqual(path.returncode, 0)
        self.assertEqual(path.stdout.strip(), str(self.config_home / "dotbat" / "dotbat.toml"))

    def test_apps_lists_and_filters(self):
        all_apps = self.cli("apps", "--all")
        self.assertEqual(all_apps.returncode, 0, all_apps.stderr)
        self.assertIn("git", all_apps.stdout)
        self.assertIn("icey", all_apps.stdout)
        active = self.cli("apps")
        self.assertNotIn("icey", active.stdout)
        as_json = self.cli("apps", "--json")
        payload = json.loads(as_json.stdout)
        self.assertTrue(any(item["name"] == "git" for item in payload))
        self.assertFalse(any(item["name"] == "icey" for item in payload))

    def test_install_dry_run_is_safe(self):
        zshrc = self.home / ".zshrc"
        zshrc.write_text("export SAFE=yes\n")
        result = self.cli("install", "--minimal", "--dry-run")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Dry run complete", result.stdout)
        self.assertEqual(zshrc.read_text(), "export SAFE=yes\n")
        self.assertFalse(list(self.state_home.glob("**/manifest.json")))
        self.assertFalse((self.bin_dir / "dotbat").exists())

    def test_real_install_in_temp_home(self):
        # Disable every application so no package manager is invoked; the
        # filesystem/backup/symlink behavior is still exercised for real.
        cfg = config_module.load(root=str(ROOT), profile="minimal", user_path=str(Path(self.tmp.name) / "none.toml"))
        overrides = "\n".join(f"{app.name} = false" for app in cfg.apps)
        user_config = self.config_home / "dotbat" / "dotbat.toml"
        user_config.parent.mkdir(parents=True, exist_ok=True)
        user_config.write_text('[profile]\ntier = "minimal"\n\n[applications]\n' + overrides + "\n")
        zshrc = self.home / ".zshrc"
        zshrc.write_text("export USER_LINE=1\n")
        result = self.cli("install", "--minimal")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(".Bat install complete", result.stdout)
        self.assertTrue(zshrc.read_text().startswith("export USER_LINE=1\n"))
        self.assertIn("# >>> dotbat initialize >>>", zshrc.read_text())
        self.assertTrue((self.home / ".tmux.conf").is_symlink())
        self.assertTrue((self.bin_dir / "dotbat").is_symlink())
        manifests = list(self.state_home.glob("**/manifest.json"))
        self.assertTrue(manifests, "expected a backup manifest")
        backup = json.loads(manifests[0].read_text())
        self.assertTrue(any(entry["kind"] == "file" for entry in backup["entries"]))
        state = json.loads((self.state_home / "dotbat" / "state.json").read_text())
        self.assertEqual(state["tier"], "minimal")

        # A second run converges without creating another backup entry for
        # unchanged symlinks.
        second = self.cli("install", "--minimal")
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertIn("up to date", second.stdout)

    def test_new_projects_open_and_backups(self):
        first = self.cli("new", "demo-project")
        self.assertEqual(first.returncode, 0, first.stderr)
        expected = self.home / "Projects" / "demo-project"
        self.assertTrue(expected.is_dir())
        projects = self.cli("projects", "--path")
        self.assertIn(str(expected), projects.stdout)
        backups = self.cli("backups")
        self.assertEqual(backups.returncode, 0)
        self.assertIn("No backups", backups.stdout)
        missing = self.cli("restore", "does-not-exist")
        self.assertEqual(missing.returncode, 1)

    def test_doctor_runs_in_temp_home(self):
        result = self.cli("doctor")
        self.assertIn(".Bat Doctor", result.stdout)
        self.assertIn("Core tools", result.stdout)


class TestBootstrapSafety(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="orrery-bootstrap-")
        self.addCleanup(self.tmp.cleanup)
        self.checkout = Path(self.tmp.name) / "checkout"
        self.checkout.mkdir()
        subprocess.run(["git", "init", str(self.checkout)], check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        subprocess.run(["git", "-C", str(self.checkout), "config", "user.name", "Orrery Tests"], check=True)
        subprocess.run(["git", "-C", str(self.checkout), "config", "user.email", "orrery-tests@example.invalid"], check=True)
        (self.checkout / "tracked.txt").write_text("base\n")
        subprocess.run(["git", "-C", str(self.checkout), "add", "tracked.txt"], check=True)
        subprocess.run(["git", "-C", str(self.checkout), "commit", "-m", "initial"], check=True, stdout=subprocess.PIPE)
        subprocess.run(["git", "-C", str(self.checkout), "branch", "-M", "main"], check=True, stdout=subprocess.PIPE)
        subprocess.run(
            ["git", "-C", str(self.checkout), "remote", "add", "origin", "https://example.invalid/orrery.git"],
            check=True,
        )

    def run_bootstrap(self) -> subprocess.CompletedProcess:
        env = os.environ.copy()
        env.update(
            {
                "ORRERY_HOME": str(self.checkout),
                "ORRERY_REPO": "https://example.invalid/orrery.git",
                "ORRERY_BRANCH": "main",
            }
        )
        return subprocess.run(
            ["sh", str(ROOT / "bootstrap.sh")],
            env=env,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )

    def test_dirty_checkout_is_refused_without_discarding_changes(self):
        local_file = self.checkout / "my-local-work.txt"
        local_file.write_text("keep this\n")
        result = self.run_bootstrap()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("local changes", result.stderr)
        self.assertEqual(local_file.read_text(), "keep this\n")

    def test_wrong_branch_is_refused_before_fetch(self):
        subprocess.run(
            ["git", "-C", str(self.checkout), "checkout", "-b", "experiment"],
            check=True,
            stdout=subprocess.PIPE,
        )
        result = self.run_bootstrap()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("expected 'main'", result.stderr)
        self.assertEqual(
            subprocess.run(
                ["git", "-C", str(self.checkout), "branch", "--show-current"],
                check=True,
                text=True,
                stdout=subprocess.PIPE,
            ).stdout.strip(),
            "experiment",
        )


class TestUtility(unittest.TestCase):
    def test_style_no_color(self):
        style = Style(enabled=False)
        self.assertEqual(style.ok("hello"), "hello")
        self.assertEqual(style.accent("hi"), "hi")
        self.assertEqual(style.paint("x", "violet"), "x")

    def test_version_semantic(self):
        parts = __version__.split(".")
        self.assertEqual(len(parts), 3)
        self.assertTrue(all(part.isdigit() for part in parts))

    def test_dotbat_root_takes_precedence_over_orrery_root(self):
        from unittest import mock

        from orrery.util import repo_root

        with mock.patch.dict(
            os.environ,
            {"DOTBAT_ROOT": "/tmp/dotbat-root", "ORRERY_ROOT": "/tmp/orrery-root"},
            clear=False,
        ):
            self.assertEqual(repo_root(), "/tmp/dotbat-root")
        with mock.patch.dict(os.environ, {"ORRERY_ROOT": "/tmp/orrery-root"}, clear=False):
            env = {k: v for k, v in os.environ.items() if k != "DOTBAT_ROOT"}
            with mock.patch.dict(os.environ, env, clear=True):
                self.assertEqual(repo_root(), "/tmp/orrery-root")


if __name__ == "__main__":
    unittest.main()
