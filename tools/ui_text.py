"""Shared, dependency-free readers for the UI catalog maintenance commands."""

import ast
import csv
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "game/text/ja.csv"
JAPANESE = re.compile(r"[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff]")
# GDScript keys are dotted (`screen.function.name`); Rust adapter keys are
# `RUST_AREA_NAME`, resolved at build time by crates/chemifacta-godot/src/translation.rs.
KEY = re.compile(r"(?:[a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+|RUST_[A-Z0-9_]+)\Z")


def group(key):
    """Review-table section: the screen/script prefix, or RUST_<AREA>."""
    if key.startswith("RUST_"):
        return "RUST_" + key.split("_")[1]
    return key.split(".")[0]


def catalog():
    with CATALOG.open(newline="", encoding="utf-8") as source:
        rows = list(csv.reader(source))
    if not rows or rows[0] != ["keys", "ja"]:
        raise ValueError("Expected Godot CSV header: keys,ja")
    result = {}
    for number, row in enumerate(rows[1:], 2):
        if len(row) != 2 or not KEY.fullmatch(row[0]) or not row[1]:
            raise ValueError(f"Invalid catalog record {number}: {row!r}")
        if row[0] in result:
            raise ValueError(f"Duplicate key: {row[0]}")
        result[row[0]] = row[1]
    return result


def strings(source, rust=False):
    """Yield (offset, end, decoded value), omitting comments and Rust chars.

    A lexer avoids treating Japanese comments, or a # inside a string, as UI
    literals. It also handles raw and multiline strings used by test fixtures.
    """
    index = 0
    while index < len(source):
        if not rust and source[index] == "#":
            end = source.find("\n", index)
            index = len(source) if end < 0 else end
            continue
        if rust and source.startswith("//", index):
            end = source.find("\n", index)
            index = len(source) if end < 0 else end
            continue
        if rust and source.startswith("/*", index):
            depth = 1
            index += 2
            while depth and index < len(source):
                if source.startswith("/*", index):
                    depth += 1
                    index += 2
                elif source.startswith("*/", index):
                    depth -= 1
                    index += 2
                else:
                    index += 1
            continue
        if rust and source[index] == "'":
            # A char literal ('"', '\\'', '\\u{..}') or a lifetime ('a): never a string.
            char = re.match(r"'(?:\\u\{[0-9a-fA-F]+\}|\\.|[^\\'\n])'", source[index:])
            index += len(char[0]) if char else 1
            continue
        identifier = index > 0 and (source[index - 1].isalnum() or source[index - 1] == "_")
        raw = re.match(r'b?r(#+)?"', source[index:]) if rust and not identifier else None
        if raw:
            start = index
            content = index + len(raw[0])
            terminator = '"' + (raw[1] or "")
            end = source.find(terminator, content)
            if end < 0:
                raise ValueError("Unterminated raw string")
            index = end + len(terminator)
            yield start, index, source[content:end]
            continue
        if source[index] in ('"', "'") and (not rust or source[index] == '"'):
            start = index
            quote = source[index]
            if not rust and source.startswith(quote * 3, index):
                quote *= 3
            index += len(quote)
            while index < len(source):
                if source[index] == "\\":
                    index += 2
                elif source.startswith(quote, index):
                    index += len(quote)
                    break
                else:
                    index += 1
            literal = source[start:index]
            try:
                value = ast.literal_eval(literal)
            except (ValueError, SyntaxError):
                value = literal[len(quote) : -len(quote)]
            yield start, index, value
            continue
        index += 1


def source_files():
    return sorted(
        list((ROOT / "game").rglob("*.gd"))
        + list((ROOT / "game").rglob("*.tscn"))
        + list((ROOT / "crates/chemifacta-godot").rglob("*.rs"))
        # TUT1: tutorial definitions name catalog keys (no Japanese of their own).
        + list((ROOT / "data/tutorial").glob("*.toml"))
        # TXT6: the calculation premises page's order file names its catalog keys.
        + list((ROOT / "game/text").glob("*.toml"))
    )


def references(entries):
    result = {key: [] for key in entries}
    for path in source_files():
        source = path.read_text(encoding="utf-8")
        for start, _, value in strings(source, rust=path.suffix == ".rs"):
            if value in result:
                result[value].append((path.relative_to(ROOT).as_posix(), source.count("\n", 0, start) + 1))
    return result
