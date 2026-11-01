#!/usr/bin/env python3
"""BAL2 release benchmark: three fresh processes at 1 and 10 fully active plants.

Build once, three warmup days, ten timed full day updates, all physical audits.
Snapshot output is an intentional BAL2 regression baseline, not a pre-PERF1 proof.
"""
import argparse
import json
from pathlib import Path
import shutil
import statistics
import subprocess

ROOT = Path(__file__).resolve().parents[1]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / 'tools/bal2-performance.json')
    parser.add_argument('--snapshot-dir', type=Path)
    args = parser.parse_args()
    cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    subprocess.run([cargo, 'build', '--release', '--locked', '-p', 'chemifacta-economy', '--example', 'regional_day'], cwd=ROOT, check=True)
    results = []
    for count in (1, 10):
        runs = []
        for repetition in range(3):
            command = [str(ROOT / 'target/release/examples/regional_day'), str(count)]
            if repetition == 0 and args.snapshot_dir:
                command.append(str(args.snapshot_dir.resolve()))
            output = subprocess.check_output(command, cwd=ROOT, text=True)
            row = json.loads(next(line.split('=', 1)[1] for line in output.splitlines() if line.startswith('BAL2_PERF_JSON=')))
            assert row['produced_factory_days'] == count * row['measured_days']
            assert row['conservation_balanced']
            runs.append(row)
            print(json.dumps(row), flush=True)
        median = statistics.median(row['mean_ms'] for row in runs)
        target = 30 if count == 1 else 150
        results.append({'factories': count, 'median_ms': median, 'target_ms': target, 'passed': median <= target, 'runs': runs})
    args.output.write_text(json.dumps(results, indent=2) + '\n')
    assert all(row['passed'] for row in results), 'BAL2 day-update performance target exceeded'

if __name__ == '__main__':
    main()
