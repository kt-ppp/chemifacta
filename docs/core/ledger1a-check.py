#!/usr/bin/env python3
"""LEDGER1a documentation audit; Python 3.11+, stdlib only, no files written.

This does not validate Rust models or benchmark their loader. The optional
--measure creates repeated, artificial TOML records in RAM only.
"""

import argparse
import collections
import gc
import hashlib
import json
from pathlib import Path
import re
import statistics
import time
import tomllib


ROOT = Path(__file__).resolve().parents[2]


def candidates():
    section = 0
    index = 0
    rows = []
    for line in (ROOT / "docs/design/phase4-candidate-list.md").read_text().splitlines():
        match = re.match(r"^(\d+)\. (.+)", line)
        if match:
            section = int(match[1])
            index = 0
        elif section and "、" in line and not line.startswith((">", "※", "これら")):
            for name in line.rstrip("。").split("、"):
                index += 1
                rows.append((f"C{section:02d}-{index:03d}", name))
    return rows


def check():
    expected = candidates()
    table = []
    categories = collections.Counter()
    ids = set()
    # Five columns: stable source occurrence, source spelling, class, target, reason.
    for line in (ROOT / "docs/core/LEDGER1a-classes.md").read_text().splitlines():
        if not re.match(r"\|[CA]\d{2}-\d{3}\|", line):
            continue
        fields = line.split("|")[1:-1]
        assert len(fields) == 5, fields
        row_id, name, category, target, reason = fields
        assert row_id not in ids, row_id
        assert category in {"段 1", "段 2", "段 3", "等級", "配合品", "重複"}, category
        assert name and target and reason
        if category == "重複":
            assert target.split()[0] in ids, (row_id, target)
        ids.add(row_id)
        categories[category] += 1
        if row_id.startswith("C"):
            table.append((row_id, name))
    assert expected == table, "candidate occurrence/order/spelling differs"
    assert len(expected) == 1647
    assert len(ids) - len(expected) == 131
    for filename in ("LEDGER1a.md", "LEDGER1a-classes.md"):
        summary = {}
        for line in (ROOT / "docs/core" / filename).read_text().splitlines():
            match = re.match(r"^\|(段 ?[123]|等級|配合品|重複)\|(\d+)\|", line)
            if match:
                category = match[1].replace("段", "段 ").replace("  ", " ")
                summary[category] = int(match[2])
        assert summary == dict(categories), (filename, summary, categories)
    print("COVERAGE", json.dumps(dict(categories), ensure_ascii=False), "total", len(ids))

    all_species = {}
    for name in ("thermo", "m12a-thermo", "ch1a-thermo"):
        path = ROOT / f"data/{name}.toml"
        document = tomllib.loads(path.read_text())
        entries = document["species"]
        for entry in entries:
            all_species[entry["id"]] = (entry["formula"], entry["phase"])
        print("THERMO", name, len(entries), dict(collections.Counter(e["phase"] for e in entries)), path.stat().st_size)
    print("UNION_SPECIES_IDS", len(all_species))
    print("UNION_SPECIES_LIST", ", ".join(sorted(all_species)))
    for name in ("brine-equilibria", "brine-purification", "equilibrium"):
        path = ROOT / f"data/{name}.toml"
        doc = tomllib.loads(path.read_text())
        print("EQUILIBRIUM", name, {k: len(v) for k, v in doc.items() if isinstance(v, list)})
    element = tomllib.loads((ROOT / "data/elements.toml").read_text())
    print("ELEMENTS", len(element["elements"]), dict(collections.Counter(e["classification"] for e in element["elements"])))

    # Mirrors only the supported-row selection in pitzer.rs, not the numerical model.
    supported = set("Na+ K+ Mg+2 Ca+2 H+ Cl- SO4-2 OH- HCO3- CO3-2 NH4+ CO2 NH3 HSO4- MgOH+ MgCO3".split())
    params = set()
    alphas = set()
    active = False
    kind = None
    for raw in (ROOT / "data/pitzer.dat").read_text(errors="replace").splitlines():
        text = raw.split("#")[0].strip()
        if text == "PITZER":
            active = True
            continue
        if not active or not text:
            continue
        fields = text.split()
        if fields[0].startswith("-"):
            kind = fields[0].upper()
            continue
        if len(fields) == 1:
            break
        arity = 3 if kind in {"-PSI", "-ZETA"} else 2
        species = tuple(sorted(fields[:arity]))
        if set(species) <= supported:
            if kind == "-ALPHAS":
                alphas.add(species)
            else:
                params.add((kind, species))
    print("PITZER_SELECTED", len(params), "alpha_pairs", len(alphas), dict(sorted(collections.Counter(x[0] for x in params).items())))
    print("INPUT_SHA256", hashlib.sha256((ROOT / "docs/design/phase4-candidate-list.md").read_bytes()).hexdigest())


def measure():
    text = (ROOT / "data/thermo.toml").read_text()
    header, *records = text.split("[[species]]")
    # Duplicate existing record shapes. Invented IDs mark this as a parse-only fixture.
    for count in (1647, 2000):
        parts = []
        for index in range(count):
            part = re.sub(r'(?m)^id = .*$', f'id = "synthetic-{index:05d}"', records[index % len(records)], count=1)
            parts.append("[[species]]" + part)
        fixture = header + "".join(parts)
        samples = []
        for _ in range(5):
            gc.collect()
            started = time.perf_counter()
            doc = tomllib.loads(fixture)
            samples.append((time.perf_counter() - started) * 1000)
            assert len(doc["species"]) == count
            del doc
        print("SYNTHETIC_PYTHON_PARSE", count, "bytes", len(fixture.encode()), "median_ms", round(statistics.median(samples), 3), "range_ms", [round(min(samples), 3), round(max(samples), 3)])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--measure", action="store_true")
    args = parser.parse_args()
    check()
    if args.measure:
        measure()
