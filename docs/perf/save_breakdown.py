"""Count exact UTF-8 JSON token spans; never reserialize numerical state."""
import json
from pathlib import Path

def fields(document):
    decoder = json.JSONDecoder()
    pos = 0
    while document[pos].isspace(): pos += 1
    assert document[pos] == '{'
    pos += 1
    result = {}
    while True:
        while document[pos].isspace(): pos += 1
        if document[pos] == '}': break
        key, pos = decoder.raw_decode(document, pos)
        while document[pos].isspace(): pos += 1
        assert document[pos] == ':'
        pos += 1
        while document[pos].isspace(): pos += 1
        start = pos
        value, pos = decoder.raw_decode(document, pos)
        result[key] = (value, document[start:pos])
        while document[pos].isspace(): pos += 1
        if document[pos] == ',': pos += 1
    return result

def count(raw): return len(raw.encode('utf-8'))

for path in sorted(Path('/tmp').glob('perf1-after-*-economy.json')):
    source = path.read_text()
    archive = fields(source)
    print(path.name, 'economy_total=', count(source))
    for key, (value, raw) in archive.items():
        print('  adapter', key, 'token_bytes=', count(raw))
        if key == 'regional_json' and isinstance(value, str):
            region = fields(value)
            print('  regional_archive_raw=', count(value))
            if 'runtime' not in region: continue
            runtime = fields(region['runtime'][1])
            for domain in ['environment', 'logistics']:
                component, token = runtime[domain]
                canonical = component if isinstance(component, str) else token
                print('  runtime', domain, 'token_bytes=', count(token), 'canonical_bytes=', count(canonical))
