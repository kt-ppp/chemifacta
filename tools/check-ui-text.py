#!/usr/bin/env python3
"""Check the UI text catalog against the sources.

Fails on:
- Japanese string literals in game/**/*.gd, game/**/*.tscn and
  crates/chemifacta-godot and data/tutorial that are neither catalogued nor listed, with a
  reason, in docs/text/inline-exceptions.json (and on stale exceptions);
- translation keys used in the sources but missing from game/text/ja.csv,
  and catalog keys no source refers to;
- Rust `format_source` calls whose placeholders differ from the catalog text
  (the catalog must keep every `{…}` of the Rust template, in order);
- adapter save-data originals (translation.rs `mod saved`) that
  game/scripts/saved_text.gd does not map to a catalog key;
- Japanese string literals in the other crates' `src/` (outside
  `#[cfg(test)]` modules): those crates return codes, and the only Japanese
  they may hold is save-data originals in a `src/saved.rs`, each mapped in
  saved_text.gd or listed with a reason in inline-exceptions.json;
- displayed, fingerprinted data originals (data/challenges/salt_lake.toml
  `provisional_note`) that saved_text.gd does not map.

Run: python3 tools/check-ui-text.py   (tools/test-godot.sh runs it first)
"""

import json
import re
import sys
from collections import Counter

sys.dont_write_bytecode = True  # keep tools/ free of __pycache__
from ui_text import JAPANESE, KEY, ROOT, catalog, group, references, source_files, strings

RUST_DIR = ROOT / "crates/chemifacta-godot/src"
SAVED_TEXT = ROOT / "game/scripts/saved_text.gd"
CALL = re.compile(r'(?:\btr|\btranslate|\bsource|\bformat_source|\blead|\bsegments)\(\s*"([A-Za-z][A-Za-z0-9_.]+)"')
FORMAT_CALL = re.compile(r'translation::format_source\(\s*"(RUST_[A-Z0-9_]+)"\s*,\s*&\[')
ARGUMENT = re.compile(r'(?<![!\w])\(\s*"(\{[^"]*\})"\s*,')
PLACEHOLDER = re.compile(r"\{\{|\}\}|\{[^{}]*\}")


def placeholders(text):
    return [token for token in PLACEHOLDER.findall(text) if token not in ("{{", "}}")]


def format_problems(entries):
    """format_source fills the catalog's {…} from call-site arguments in order."""
    problems = []
    for path in sorted(RUST_DIR.rglob("*.rs")):
        source = path.read_text(encoding="utf-8")
        for match in FORMAT_CALL.finditer(source):
            depth, end = 1, match.end()
            while depth:
                depth += {"[": 1, "]": -1}.get(source[end], 0)
                end += 1
            written = ARGUMENT.findall(source[match.end() : end - 1])
            expected = placeholders(entries.get(match[1], ""))
            if written != expected:
                line = source.count("\n", 0, match.start()) + 1
                problems.append(
                    f"{path.relative_to(ROOT)}:{line}: {match[1]} placeholders {expected} "
                    f"do not match the call's arguments {written}"
                )
    return problems


def saved_text_problems(entries):
    """Every adapter save-data original needs a display mapping to a key."""
    problems = []
    rust = (RUST_DIR / "translation.rs").read_text(encoding="utf-8")
    module = rust[rust.find("pub(crate) mod saved {") :]
    module = module[: module.find("\n}\n")]
    originals = [value.rstrip("\n") for _, _, value in strings(module, rust=True)]
    gdscript = SAVED_TEXT.read_text(encoding="utf-8")
    mapped = {value for _, _, value in strings(gdscript)}
    for original in originals:
        if original not in mapped:
            problems.append(f"translation.rs saved original {original!r} has no mapping in saved_text.gd")
    for key in re.findall(r'"(saved_text\.[a-z0-9_.]+)"', gdscript):
        if key not in entries:
            problems.append(f"saved_text.gd: missing key {key}")
    return problems


def test_ranges(source):
    """Spans of `#[cfg(test)] mod name { ... }` blocks (brace-matched)."""
    spans = []
    pattern = r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{"
    for match in re.finditer(pattern, source):
        depth, end = 1, match.end()
        while depth and end < len(source):
            depth += {"{": 1, "}": -1}.get(source[end], 0)
            end += 1
        spans.append((match.start(), end))
    return spans


def upstream_problems(allowed, seen):
    """Upstream crates hold no display text, only mapped save-data originals."""
    problems = []
    mapped = {value for _, _, value in strings(SAVED_TEXT.read_text(encoding="utf-8"))}
    for crate in sorted((ROOT / "crates").iterdir()):
        if crate.name == "chemifacta-godot" or not (crate / "src").is_dir():
            continue
        for path in sorted((crate / "src").rglob("*.rs")):
            name = path.relative_to(ROOT).as_posix()
            source = path.read_text(encoding="utf-8")
            tests = test_ranges(source)
            for offset, _, value in strings(source, rust=True):
                if not JAPANESE.search(value) or any(a <= offset < b for a, b in tests):
                    continue
                line = source.count("\n", 0, offset) + 1
                if (name, value) in allowed:
                    seen.add((name, value))
                elif path.name != "saved.rs":
                    problems.append(f"{name}:{line}: Japanese literal in an upstream crate {value!r} (return a code)")
                elif value not in mapped:
                    problems.append(f"{name}:{line}: save-data original {value!r} has no mapping in saved_text.gd")
    return problems


def data_problems():
    """Displayed data originals that a save fingerprints must stay mapped."""
    problems = []
    mapped = {value for _, _, value in strings(SAVED_TEXT.read_text(encoding="utf-8"))}
    toml = (ROOT / "data/challenges/salt_lake.toml").read_text(encoding="utf-8")
    note = re.search(r'^provisional_note = "(.*)"$', toml, re.M)
    if not note or note[1] not in mapped:
        problems.append("data/challenges/salt_lake.toml: provisional_note has no mapping in saved_text.gd")
    return problems


def main():
    entries = catalog()
    exception_file = ROOT / "docs/text/inline-exceptions.json"
    exceptions = json.loads(exception_file.read_text(encoding="utf-8"))
    allowed = {(item["file"], item["text"]): item["reason"] for item in exceptions}
    if len(allowed) != len(exceptions) or any(not reason.strip() for reason in allowed.values()):
        raise ValueError("Exceptions must be unique and have a reason")
    seen = set()
    problems = []
    for path in source_files():
        name = path.relative_to(ROOT).as_posix()
        source = path.read_text(encoding="utf-8")
        for offset, _, value in strings(source, rust=path.suffix == ".rs"):
            if not JAPANESE.search(value):
                continue
            line = source.count("\n", 0, offset) + 1
            if (name, value) in allowed:
                seen.add((name, value))
            else:
                problems.append(f"{name}:{line}: uncatalogued Japanese literal {value!r}")
        # TUT1: every `tutorial.…` string of the tutorial data is a key.
        if path.suffix == ".toml":
            for offset, _, value in strings(source):
                if value.startswith("tutorial.") and value not in entries:
                    problems.append(f"{name}:{source.count(chr(10), 0, offset) + 1}: missing key {value}")
        # Restrict to translation/source calls: dotted identifiers and paths
        # elsewhere are not translation keys.
        for match in CALL.finditer(source):
            key = match[1]
            if KEY.fullmatch(key) and key not in entries:
                problems.append(f"{name}:{source.count(chr(10), 0, match.start()) + 1}: missing key {key}")
    problems += upstream_problems(allowed, seen)
    problems += data_problems()
    for name, text in allowed.keys() - seen:
        problems.append(f"{name}: stale literal exception {text!r}")
    for key, locations in references(entries).items():
        if not locations:
            problems.append(f"Catalog key has no source reference: {key}")
    problems += format_problems(entries)
    problems += saved_text_problems(entries)
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        print(f"UI TEXT FAIL: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print(f"UI TEXT PASS: {len(entries)} keys; 0 uncatalogued Japanese literals; {len(allowed)} documented non-UI exceptions")
    for name, count in sorted(Counter(group(key) for key in entries).items()):
        print(f"  {name}: {count}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError) as error:
        print(f"UI TEXT FAIL: {error}", file=sys.stderr)
        sys.exit(1)
