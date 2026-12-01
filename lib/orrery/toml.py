"""TOML loading with a small, well-tested fallback parser.

macOS ships Python 3.9 on a bare machine, which predates ``tomllib``. Orrery
still needs to read its own configuration before Homebrew (and a newer Python)
may exist, so this module uses ``tomllib`` when available and otherwise parses
the conservative TOML subset used by Orrery's own files:

* comments, bare keys, dotted tables, arrays of tables
* basic and literal strings (including multi-line)
* booleans, integers, floats
* arrays (including trailing commas and multi-line)
* inline tables
* dates are accepted as plain strings (Orrery does not use them)

It is deliberately not a general-purpose TOML implementation. It raises
``TomlError`` with a line number instead of guessing.
"""

from __future__ import annotations

import re
from typing import Any, Dict, List, Optional, Tuple

try:  # Python 3.11+
    import tomllib as _tomllib  # type: ignore
except ModuleNotFoundError:  # pragma: no cover - exercised on Python 3.9
    _tomllib = None


class TomlError(ValueError):
    def __init__(self, message: str, line: int = 0):
        self.line = line
        location = " (line {0})".format(line) if line else ""
        super().__init__(message + location)


def loads(text: str) -> Dict[str, Any]:
    """Parse TOML text into a dictionary."""
    if _tomllib is not None:
        try:
            return _tomllib.loads(text)
        except Exception as exc:  # tomllib.TOMLDecodeError
            raise TomlError(str(exc))
    return _Parser(text).parse()


def load(path: str) -> Dict[str, Any]:
    with open(path, "r", encoding="utf-8") as handle:
        return loads(handle.read())


# ---------------------------------------------------------------------------
# Fallback parser
# ---------------------------------------------------------------------------

_BARE_KEY = re.compile(r"^[A-Za-z0-9_-]+$")
_NUMBER = re.compile(r"^[+-]?(?:0|[1-9][0-9_]*)(?:\.[0-9_]+)?(?:[eE][+-]?[0-9]+)?$")
_DATE = re.compile(r"^\d{4}-\d{2}-\d{2}(?:[Tt ].*)?$")


class _Parser:
    def __init__(self, text: str):
        self.text = text
        self.lines = text.splitlines()
        self.root: Dict[str, Any] = {}
        self.table: Dict[str, Any] = self.root
        self.index = 0

    # -- public ------------------------------------------------------------
    def parse(self) -> Dict[str, Any]:
        pending = ""
        while self.index < len(self.lines):
            raw = self.lines[self.index]
            self.index += 1
            line = _strip_comment(raw).strip()
            if not line:
                continue
            if pending:
                line = pending + " " + line
                pending = ""
            if line.startswith("["):
                self._header(line)
                continue
            if "=" not in line:
                raise TomlError("expected 'key = value'", self.index)
            key, value = line.split("=", 1)
            key = key.strip()
            value = value.strip()
            if not _valid_key_path(key):
                raise TomlError("invalid key {0!r}".format(key), self.index)
            # Continue reading multi-line arrays and strings.
            combined, pending = self._collect(value)
            self._assign(key, self._parse_value(combined))
        if pending:
            raise TomlError("unterminated value", self.index)
        return self.root

    # -- internals ---------------------------------------------------------
    def _header(self, line: str) -> None:
        is_array = line.startswith("[[")
        closing = "]]" if is_array else "]"
        if not line.endswith(closing):
            raise TomlError("unterminated table header", self.index)
        name = line[2:-2].strip() if is_array else line[1:-1].strip()
        if not name or not _valid_key_path(name):
            raise TomlError("invalid table name {0!r}".format(name), self.index)
        parts = _split_key(name)
        node = self.root
        for part in parts[:-1]:
            existing = node.get(part)
            if existing is None:
                existing = {}
                node[part] = existing
            if isinstance(existing, list):
                if not existing or not isinstance(existing[-1], dict):
                    raise TomlError("cannot extend non-table array", self.index)
                existing = existing[-1]
            if not isinstance(existing, dict):
                raise TomlError("key {0!r} is not a table".format(part), self.index)
            node = existing
        last = parts[-1]
        if is_array:
            existing = node.get(last)
            if existing is None:
                existing = []
                node[last] = existing
            if not isinstance(existing, list):
                raise TomlError("key {0!r} is not an array of tables".format(last), self.index)
            table: Dict[str, Any] = {}
            existing.append(table)
            self.table = table
        else:
            existing = node.get(last)
            if existing is None:
                existing = {}
                node[last] = existing
            if not isinstance(existing, dict):
                raise TomlError("key {0!r} is not a table".format(last), self.index)
            self.table = existing

    def _collect(self, value: str) -> Tuple[str, str]:
        """Read continuation lines for arrays and multi-line strings."""
        while not _balanced(value):
            if self.index >= len(self.lines):
                raise TomlError("unterminated value", self.index)
            value += "\n" + _strip_comment(self.lines[self.index])
            self.index += 1
        if value.startswith('"""') and value.count('"""') < 2:
            raise TomlError("unterminated multi-line string", self.index)
        return value, ""

    def _assign(self, dotted_key: str, value: Any) -> None:
        parts = _split_key(dotted_key)
        node = self.table
        for part in parts[:-1]:
            child = node.get(part)
            if child is None:
                child = {}
                node[part] = child
            if not isinstance(child, dict):
                raise TomlError("key {0!r} is not a table".format(part), self.index)
            node = child
        if parts[-1] in node:
            raise TomlError("duplicate key {0!r}".format(parts[-1]), self.index)
        node[parts[-1]] = value

    def _parse_value(self, value: str) -> Any:
        value = value.strip()
        if value.startswith('"""'):
            if not value.endswith('"""'):
                raise TomlError("unterminated multi-line string", self.index)
            body = value[3:-3]
            if body.startswith("\n"):
                body = body[1:]
            return body.replace('\\"""', '"""')
        if value.startswith("'''"):
            if not value.endswith("'''"):
                raise TomlError("unterminated literal string", self.index)
            return value[3:-3]
        if value.startswith('"'):
            return _parse_basic_string(value, self.index)
        if value.startswith("'"):
            if not value.endswith("'") or len(value) < 2:
                raise TomlError("unterminated literal string", self.index)
            return value[1:-1]
        if value.startswith("["):
            if not value.endswith("]"):
                raise TomlError("unterminated array", self.index)
            return self._parse_array(value[1:-1])
        if value.startswith("{"):
            if not value.endswith("}"):
                raise TomlError("unterminated inline table", self.index)
            return self._parse_inline_table(value[1:-1])
        if value in ("true", "false"):
            return value == "true"
        cleaned = value.replace("_", "")
        if _NUMBER.match(cleaned):
            if any(ch in cleaned for ch in ".eE"):
                try:
                    return float(cleaned)
                except ValueError:
                    pass
            else:
                try:
                    return int(cleaned, 10)
                except ValueError:
                    pass
        if _DATE.match(value):
            return value
        raise TomlError("unsupported value {0!r}".format(value), self.index)

    def _parse_array(self, body: str) -> List[Any]:
        values: List[Any] = []
        for chunk in _split_top_level(body, ","):
            chunk = chunk.strip()
            if not chunk:
                continue
            values.append(self._parse_value(chunk))
        return values

    def _parse_inline_table(self, body: str) -> Dict[str, Any]:
        table: Dict[str, Any] = {}
        for chunk in _split_top_level(body, ","):
            chunk = chunk.strip()
            if not chunk:
                continue
            if "=" not in chunk:
                raise TomlError("expected 'key = value' in inline table", self.index)
            key, raw = chunk.split("=", 1)
            key = key.strip()
            if not _valid_key_path(key):
                raise TomlError("invalid key {0!r}".format(key), self.index)
            node = table
            parts = _split_key(key)
            for part in parts[:-1]:
                node = node.setdefault(part, {})
            node[parts[-1]] = self._parse_value(raw.strip())
        return table


def _strip_comment(line: str) -> str:
    """Remove a trailing comment, respecting quoted strings."""
    quote = None
    escaped = False
    for i, ch in enumerate(line):
        if escaped:
            escaped = False
            continue
        if quote == '"' and ch == "\\":
            escaped = True
            continue
        if quote:
            if ch == quote:
                quote = None
            continue
        if ch in ("'", '"'):
            quote = ch
            continue
        if ch == "#":
            return line[:i]
    return line


def _balanced(value: str) -> bool:
    """True when arrays and strings in *value* are closed."""
    square = 0
    curly = 0
    quote = None
    triple = False
    escaped = False
    i = 0
    while i < len(value):
        if quote == '"""' and value.startswith('"""', i):
            quote = None
            i += 3
            continue
        if triple:
            i += 1
            continue
        ch = value[i]
        if escaped:
            escaped = False
            i += 1
            continue
        if quote == '"' and ch == "\\":
            escaped = True
            i += 1
            continue
        if quote:
            if quote == '"' and value.startswith('"""', i):
                quote = None
                i += 3
                continue
            if ch == quote:
                quote = None
            i += 1
            continue
        if value.startswith('"""', i):
            quote = '"""'
            triple = True
            i += 3
            continue
        if ch in ("'", '"'):
            quote = ch
            i += 1
            continue
        if ch == "[":
            square += 1
        elif ch == "]":
            square -= 1
        elif ch == "{":
            curly += 1
        elif ch == "}":
            curly -= 1
        i += 1
    if quote and quote != '"""':
        return False
    if triple:
        # A triple-quoted string may span lines; closing is checked by the caller.
        return value.count('"""') >= 2
    return square <= 0 and curly <= 0


def _parse_basic_string(value: str, line: int) -> str:
    if not value.endswith('"') or len(value) < 2:
        raise TomlError("unterminated string", line)
    body = value[1:-1]
    out: List[str] = []
    escapes = {
        "b": "\b",
        "t": "\t",
        "n": "\n",
        "f": "\f",
        "r": "\r",
        '"': '"',
        "\\": "\\",
    }
    i = 0
    while i < len(body):
        ch = body[i]
        if ch != "\\":
            out.append(ch)
            i += 1
            continue
        i += 1
        if i >= len(body):
            raise TomlError("trailing backslash in string", line)
        esc = body[i]
        if esc in escapes:
            out.append(escapes[esc])
            i += 1
        elif esc in ("u", "U"):
            width = 4 if esc == "u" else 8
            digits = body[i + 1 : i + 1 + width]
            if len(digits) != width or not re.match(r"^[0-9A-Fa-f]+$", digits):
                raise TomlError("invalid unicode escape", line)
            out.append(chr(int(digits, 16)))
            i += 1 + width
        else:
            raise TomlError("invalid escape \\{0}".format(esc), line)
    return "".join(out)


def _split_top_level(body: str, separator: str) -> List[str]:
    parts: List[str] = []
    start = 0
    square = 0
    curly = 0
    quote = None
    escaped = False
    for i, ch in enumerate(body):
        if escaped:
            escaped = False
            continue
        if quote == '"' and ch == "\\":
            escaped = True
            continue
        if quote:
            if ch == quote:
                quote = None
            continue
        if ch in ("'", '"'):
            quote = ch
        elif ch == "[":
            square += 1
        elif ch == "]":
            square -= 1
        elif ch == "{":
            curly += 1
        elif ch == "}":
            curly -= 1
        elif ch == separator and square == 0 and curly == 0:
            parts.append(body[start:i])
            start = i + 1
    parts.append(body[start:])
    return parts


def _split_key(key: str) -> List[str]:
    if '"' in key or "'" in key:
        parts = []
        token = ""
        quote = None
        for ch in key:
            if quote:
                if ch == quote:
                    quote = None
                else:
                    token += ch
                continue
            if ch in ("'", '"'):
                quote = ch
            elif ch == ".":
                parts.append(token.strip())
                token = ""
            else:
                token += ch
        parts.append(token.strip())
        return parts
    return [part.strip() for part in key.split(".")]


def _valid_key_path(key: str) -> bool:
    if not key:
        return False
    for part in _split_key(key):
        if not part:
            return False
        if not _BARE_KEY.match(part) and not part.startswith(('"', "'")):
            return False
    return True


def dumps(value: Any, _prefix: str = "") -> str:
    """Emit a small, readable TOML document (used by ``orrery config init``)."""
    lines: List[str] = []
    tables: List[Tuple[str, Dict[str, Any]]] = []
    for key, item in value.items():
        if isinstance(item, dict):
            tables.append((key, item))
        else:
            lines.append("{0} = {1}".format(key, _dump_value(item)))
    for name, table in tables:
        section = "{0}.{1}".format(_prefix, name) if _prefix else name
        lines.append("")
        lines.append("[{0}]".format(section))
        nested: List[Tuple[str, Dict[str, Any]]] = []
        for key, item in table.items():
            if isinstance(item, dict):
                nested.append((key, item))
            else:
                lines.append("{0} = {1}".format(key, _dump_value(item)))
        for key, item in nested:
            lines.append(dumps(item, section + "." + key).strip())
    return "\n".join(lines).strip() + "\n"


def _dump_value(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(value, (int, float)):
        return str(value)
    if isinstance(value, (list, tuple)):
        return "[" + ", ".join(_dump_value(item) for item in value) + "]"
    raise TypeError("cannot serialise {0!r}".format(value))
