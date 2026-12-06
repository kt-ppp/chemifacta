#!/usr/bin/env python3
"""Verify the source/name audit and count permissions without building Rust."""
from pathlib import Path
import collections
import hashlib
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
records = {}
sources = {}
properties = []
bindings = []
for path in sorted((ROOT / 'data/ledger').glob('*.toml')):
    document = tomllib.loads(path.read_text())
    assert document['schema_version'] == 1, path
    for record in document.get('records', []):
        assert record['id'] not in records, record['id']
        records[record['id']] = record
    for source in document.get('sources', []):
        assert source['id'] not in sources, source['id']
        sources[source['id']] = source
    properties += document.get('properties', [])
    bindings += document.get('bindings', [])
expected = {}
for line in (ROOT / 'docs/core/LEDGER1a-classes.md').read_text().splitlines():
    if re.match(r'\|[CA]\d{2}-\d{3}\|', line):
        fields = line.split('|')
        key = 'candidate.' + fields[1].lower().replace('-', '_')
        expected[key] = fields[2]
assert len(expected) == 1777
assert {k: v['name'] for k, v in records.items() if k.startswith('candidate.')} == expected
for source in sources.values():
    path = ROOT / source['revision']
    if path.is_file():
        assert hashlib.sha256(path.read_bytes()).hexdigest() == source['sha256'], source['id']
assert len({p['id'] for p in properties}) == len(properties)
counts = collections.Counter()
for prop in properties:
    source = sources[prop['source']]
    assert prop['record'] in records
    if not prop['legacy']:
        assert prop['permission'] == source['permission'] == 'cleared', prop['id']
    counts[prop['permission'], prop['legacy']] += len(prop['values'])
assert all(binding['record'] in records for binding in bindings)
print(f'LEDGER PASS: {len(expected)} names, {len(records)} records, {len(bindings)} bindings, {len(properties)} properties, {len(sources)} sources')
for permission in ['cleared', 'on_hold', 'unconfirmed']:
    print(f'{permission}: new={counts[permission, False]} inherited={counts[permission, True]} numeric cells (including table temperatures; excluding uncertainty metadata)')
