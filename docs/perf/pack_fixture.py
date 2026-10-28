#!/usr/bin/env python3
"""Pack untouched pre-PERF1 JSON bytes with a tiny test-only LZ codec.

No rounding, JSON parsing, or normalization: the regression fixture contains the
entire original state. Decoder lives in economy/tests/perf1.rs and uses std only.
Usage: pack_fixture.py /tmp/perf1-before-states crates/chemifacta-economy/tests/fixtures/perf1
"""
import hashlib
import json
from pathlib import Path
import struct
import sys


def pack(data, base=b""):
    out = bytearray(b"PF1LZ1" + struct.pack("<Q", len(data)))
    data = base + data
    seen = {}
    anchors = {
        data[i:i + 32]: i for i in range(0, max(0, len(base) - 31), 8)
    }
    literal = bytearray()
    i = len(base)

    def flush():
        if literal:
            out.append(len(literal) - 1)
            out.extend(literal)
            literal.clear()

    while i < len(data):
        key = data[i:i + 4]
        previous = seen.get(key)
        seen[key] = i
        count = 0
        for candidate in (previous, anchors.get(data[i:i + 32])):
            if candidate is None or i - candidate > 0xffffffff:
                continue
            length = 0
            limit = min(130, len(data) - i)
            while length < limit and data[candidate + length] == data[i + length]:
                length += 1
            if length > count:
                count = length
                previous = candidate
        if count >= 6:
            flush()
            out.append(128 + count - 3)
            out.extend(struct.pack("<I", i - previous))
            for position in range(i + 1, i + count):
                seen[data[position:position + 4]] = position
            i += count
        else:
            literal.append(data[i])
            i += 1
            if len(literal) == 128:
                flush()
    flush()
    return out


def main():
    source, target = map(Path, sys.argv[1:])
    target.mkdir(parents=True, exist_ok=True)
    manifest = {}
    for count in (1, 10):
        for field in ("runtime", "world", "economy"):
            name = f"{field}-{count}.json"
            data = (source / name).read_bytes()
            base_name = f"{field}-1.json" if count == 10 else None
            base = (source / base_name).read_bytes() if base_name else b""
            packed = pack(data, base)
            (target / (name + ".pf1")).write_bytes(packed)
            manifest[name] = {
                "original_bytes": len(data),
                "packed_bytes": len(packed),
                "sha256": hashlib.sha256(data).hexdigest(),
                "base": base_name,
            }
            print(name, len(data), len(packed), flush=True)
    (target / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
