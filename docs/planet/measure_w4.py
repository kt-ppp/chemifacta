#!/usr/bin/env python3
"""W4 measurement: pre-W4 and W4 `measure_w1` binaries in alternating order.

Each run is a separate process of `measure_w1 1 <mode>` (one 30-day run after
the shared setup and 3 warm-up days). The pre-W4 binary is built from revision
7d2e1dc (see docs/planet/W4.md); it has no parallel mode. Prints and writes
JSON with every sample and the medians.

Usage: measure_w4.py <pre-W4 measure_w1> <W4 measure_w1> <output.json> [repeats]
"""
import json
import os
import re
import statistics
import subprocess
import sys

before, after, output = sys.argv[1:4]
repeats = int(sys.argv[4]) if len(sys.argv) > 4 else 3
RUN = re.compile(r"run 0: ([0-9.]+) ms/day, factory-days produced (\d+)/(\d+)")


def run(binary, mode, sequential):
    env = dict(os.environ)
    env.pop("MEASURE_W1_SAVE", None)
    env["MEASURE_W1_SEQUENTIAL"] = "1" if sequential else "0"
    out = subprocess.run([binary, "1", mode], capture_output=True, text=True, env=env, check=True)
    match = RUN.search(out.stderr)
    assert match, out.stderr
    produced, possible = int(match.group(2)), int(match.group(3))
    assert produced == possible, out.stderr
    save = re.search(r"planet save: (\d+) bytes", out.stdout)
    return float(match.group(1)), produced, int(save.group(1)) if save else None


results = {"load": os.getloadavg(), "repeats": repeats, "modes": {}}
for mode in ("6", "6x"):
    samples = {"pre-W4": [], "W4 parallel": [], "W4 sequential": []}
    detail = {}
    for repetition in range(repeats):
        order = [("pre-W4", before, True), ("W4 parallel", after, False), ("W4 sequential", after, True)]
        if repetition % 2:
            order.reverse()
        for label, binary, sequential in order:
            ms, produced, save = run(binary, mode, sequential)
            samples[label].append(ms)
            detail[label] = {"factory_days": produced, "planet_save_bytes": save}
            print(f"{mode} {label}: {ms:.3f} ms/day ({produced} factory-days)", flush=True)
    results["modes"][mode] = {
        "samples_ms_per_day": samples,
        "median_ms_per_day": {k: statistics.median(v) for k, v in samples.items()},
        "last_run": detail,
    }
results["load_after"] = os.getloadavg()
with open(output, "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps({m: r["median_ms_per_day"] for m, r in results["modes"].items()}, indent=2))
