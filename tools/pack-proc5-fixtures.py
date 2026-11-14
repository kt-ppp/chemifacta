#!/usr/bin/env python3
"""Pack explicit PROC5 snapshot JSONs with the existing test-only PF1LZ1 format.

Generate inputs with PROC5_PERF_SNAPSHOT_DIR=<folder> cargo test -p
chemifacta-economy --test all perf1::. Baseline differences are intentional;
this tool never changes historical fixtures/perf1 or production serializers.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct


def pack(data: bytes, base: bytes = b'') -> bytes:
    combined = base + data
    output = bytearray(b'PF1LZ1' + struct.pack('<Q', len(data)))
    positions = {combined[i:i+3]: i for i in range(max(0, len(base)-2))}
    literal = bytearray()

    def flush():
        if literal:
            output.append(len(literal)-1)
            output.extend(literal)
            literal.clear()

    i = len(base)
    while i < len(combined):
        previous = positions.get(combined[i:i+3]) if i+3 <= len(combined) else None
        length = 0
        if previous is not None:
            while length < 130 and i+length < len(combined) and combined[previous+length] == combined[i+length]:
                length += 1
        if length >= 6:
            flush()
            output.append(128+length-3)
            output.extend(struct.pack('<I', i-previous))
            end = i+length
        else:
            literal.append(combined[i])
            if len(literal) == 128:
                flush()
            end = i+1
        for pos in range(i, end):
            if pos+3 <= len(combined):
                positions[combined[pos:pos+3]] = pos
        i = end
    flush()
    return bytes(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('--output', type=Path, default=Path(__file__).resolve().parents[1]/'crates/chemifacta-economy/tests/fixtures/proc5')
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    manifest = {}

    def write_snapshot(name, data, base_name=None, base=b''):
        packed = pack(data, base)
        target = args.output/f'{name}.pf1'
        target.write_bytes(packed)
        manifest[name] = {
            'original_bytes': len(data),
            'packed_bytes': len(packed),
            'sha256': hashlib.sha256(data).hexdigest(),
            'base': base_name,
        }
        print(f'{target.name}: {len(data)} -> {len(packed)} bytes')

    for component in ['world', 'runtime', 'economy']:
        first = (args.source/f'{component}-1.json').read_bytes()
        for count in [1, 10]:
            data = (args.source/f'{component}-{count}.json').read_bytes()
            write_snapshot(
                f'{component}-{count}.json', data,
                None if count == 1 else f'{component}-1.json',
                b'' if count == 1 else first,
            )
    data = (args.source/'economy-legacy-10.json').read_bytes()
    write_snapshot('economy-legacy-10.json', data)
    (args.output/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')


if __name__ == '__main__':
    main()
