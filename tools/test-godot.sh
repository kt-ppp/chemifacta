#!/usr/bin/env bash
# Complete fresh-checkout pipeline: download -> build -> import -> GDScript tests.
set -euo pipefail
source "$(dirname "$0")/common.sh"
# Logs and test saves go to RAM when available (/dev/shm), not the SSD.
log_dir="$(mktemp -d -p "$( [[ -d /dev/shm && -w /dev/shm ]] && echo /dev/shm || echo "${TMPDIR:-/tmp}")" chemifacta-godot-tests.XXXXXX)"
timings_file="$log_dir/timings.tsv"
suite_start_epoch="$EPOCHREALTIME"
cleanup() {
  if [[ -f "$timings_file" ]]; then
    python3 -B - "$timings_file" "$suite_start_epoch" "$EPOCHREALTIME" <<'PY'
import sys
from pathlib import Path

timings_path = Path(sys.argv[1])
total_wall = float(sys.argv[3]) - float(sys.argv[2])
rows = [line.split("\t") for line in timings_path.read_text().splitlines() if line.strip()]
print("\n== Godot test timing summary ==")
print(f"{'Suite':<28} {'Real(s)':>8} {'User(s)':>8} {'Sys(s)':>7} {'RSS(MB)':>8}  Checks/Marker")
tests_real = 0.0
for name, real, user, sys_t, rss, log_path in rows:
    r = float(real)
    if name not in ("check-ui-text", "build-godot", "import"):
        tests_real += r
    marker = ""
    if log_path and Path(log_path).is_file():
        for line in reversed(Path(log_path).read_text(errors="replace").splitlines()):
            if "PASS" in line or "FAIL:" in line:
                marker = line.strip()
                break
    rss_mb = float(rss) / 1024.0
    print(f"{name:<28} {r:8.2f} {float(user):8.2f} {float(sys_t):7.2f} {rss_mb:8.1f}  {marker}")
print(f"Total tests (excl. pre/build/import): {tests_real:.2f}s ({tests_real/60.0:.2f} min)")
print(f"Total pipeline wall time:             {total_wall:.2f}s ({total_wall/60.0:.2f} min)")
PY
  fi
  if [[ -n "${log_dir:-}" ]]; then
    rm -rf "$log_dir"
  fi
}
trap cleanup EXIT
record_time() {
  local name="$1" time_file="$2" log_path="${3:-}"
  if [[ -s "$time_file" ]]; then
    local real user sys rss
    IFS=$'\t' read -r real user sys rss < "$time_file" || return 0
    printf 'TIME %-28s %7ss (user %ss, sys %ss, maxrss %s KB)\n' "$name" "$real" "$user" "$sys" "$rss"
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$name" "$real" "$user" "$sys" "$rss" "$log_path" >> "$timings_file"
  fi
}
run_step_timed() {
  local name="$1"
  shift
  local time_file="$log_dir/$name.time"
  local rc=0
  /usr/bin/time -f "%e\t%U\t%S\t%M" -o "$time_file" "$@" || rc=$?
  record_time "$name" "$time_file" ""
  return "$rc"
}
run_step_timed check-ui-text python3 "$PROJECT_ROOT/tools/check-ui-text.py"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
run_step_timed build-godot "$PROJECT_ROOT/tools/build-godot.sh"
run_checked() {
  local log_file="$1"
  shift
  local name
  name="$(basename "$log_file" .log)"
  local time_file="$log_dir/$name.time"
  # Godot can return 0 even after a GDScript parse error; inspect both signals.
  if ! /usr/bin/time -f "%e\t%U\t%S\t%M" -o "$time_file" timeout "${GODOT_TEST_TIMEOUT_SECONDS:-90}" "$@" >"$log_file" 2>&1; then
    cat "$log_file"
    record_time "$name" "$time_file" "$log_file"
    return 1
  fi
  cat "$log_file"
  if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$log_file"; then
    record_time "$name" "$time_file" "$log_file"
    return 1
  fi
  record_time "$name" "$time_file" "$log_file"
}
run_checked "$log_dir/import.log" "$PROJECT_ROOT/tools/import-godot.sh"
run_checked "$log_dir/text.log" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/text_catalog_test.gd
grep -Fq 'T1 TEXT PASS' "$log_dir/text.log"
run_checked "$log_dir/test.log" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/smoke_test.gd
grep -q 'M2-G PASS' "$log_dir/test.log"
run_checked "$log_dir/lab.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/lab_smoke_test.gd
grep -q 'M5 PASS' "$log_dir/lab.log"
run_checked "$log_dir/notebook.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/notebook_smoke_test.gd
grep -Fq 'M5.2 PASS' "$log_dir/notebook.log"
run_checked "$log_dir/challenge.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/challenge_smoke_test.gd
grep -Fq 'M6-UI PASS' "$log_dir/challenge.log"
run_checked "$log_dir/facility-data.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/facility_test.gd
grep -Fq 'M8 DATA PASS' "$log_dir/facility-data.log"
run_checked "$log_dir/facility-view.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/facility_view_test.gd
grep -Fq 'M8 VIEW PASS' "$log_dir/facility-view.log"
run_checked "$log_dir/process.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/process_test.gd
grep -Fq 'M9 PROCESS PASS' "$log_dir/process.log"
run_checked "$log_dir/process-view.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/process_view_test.gd
grep -Fq 'M9 VIEW PASS' "$log_dir/process-view.log"
# Verify process exit as well as the marker: the old detached worker could
# segfault after printing PASS while the GDExtension library was unloading.
for shutdown_case in ref-release runner-close node-free scene-switch app-quit; do
  run_checked "$log_dir/process-shutdown-$shutdown_case.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/process_shutdown_test.gd -- "--case=$shutdown_case"
  grep -Fq "M9.1 SHUTDOWN PASS $shutdown_case " "$log_dir/process-shutdown-$shutdown_case.log"
done
run_checked "$log_dir/region.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/region_test.gd
grep -Fq 'M10G PASS' "$log_dir/region.log"
run_checked "$log_dir/location.log" env XDG_DATA_HOME="$log_dir/data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://scripts/location_test.gd
grep -Fq 'M12UI PASS' "$log_dir/location.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/sandbox.log" env XDG_DATA_HOME="$log_dir/sandbox-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/sandbox_smoke_test.gd
grep -Fq 'S SANDBOX PASS' "$log_dir/sandbox.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/m14.log" env XDG_DATA_HOME="$log_dir/m14-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/m14_smoke_test.gd
grep -Fq 'M14 PASS' "$log_dir/m14.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/sx1.log" env XDG_DATA_HOME="$log_dir/sx1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/sx1_smoke_test.gd
grep -Fq 'SX1 PASS' "$log_dir/sx1.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/ops1.log" env XDG_DATA_HOME="$log_dir/ops1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/ops1_smoke_test.gd
grep -Fq 'OPS1 PASS' "$log_dir/ops1.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/t1b.log" env XDG_DATA_HOME="$log_dir/t1b-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/t1b_smoke_test.gd
grep -Fq 'T1B PASS' "$log_dir/t1b.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/r1.log" env XDG_DATA_HOME="$log_dir/r1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/r1_smoke_test.gd
grep -Fq 'R1 PASS' "$log_dir/r1.log"

GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/r2.log" env XDG_DATA_HOME="$log_dir/r2-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/r2_smoke_test.gd
grep -Fq 'R2 PASS' "$log_dir/r2.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/ch1c1.log" env XDG_DATA_HOME="$log_dir/ch1c1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/ch1c1_smoke_test.gd
grep -Fq 'CH1C1 PASS' "$log_dir/ch1c1.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/ch1c2.log" env XDG_DATA_HOME="$log_dir/ch1c2-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/ch1c2_smoke_test.gd
grep -Fq 'CH1C2 PASS' "$log_dir/ch1c2.log"
GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/ch1c2_1.log" env XDG_DATA_HOME="$log_dir/ch1c2_1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/ch1c2_1_smoke_test.gd
grep -Fq 'CH1C2_1 PASS' "$log_dir/ch1c2_1.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/r3b.log" env XDG_DATA_HOME="$log_dir/r3b-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/r3b_smoke_test.gd
grep -Fq 'R3B PASS' "$log_dir/r3b.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/r3c.log" env XDG_DATA_HOME="$log_dir/r3c-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/r3c_smoke_test.gd
grep -Fq 'R3C PASS' "$log_dir/r3c.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/p4a.log" env XDG_DATA_HOME="$log_dir/p4a-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/p4a_smoke_test.gd
grep -Fq 'P4A PASS' "$log_dir/p4a.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/p4b.log" env XDG_DATA_HOME="$log_dir/p4b-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/p4b_smoke_test.gd
grep -Fq 'P4B PASS' "$log_dir/p4b.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/p4c.log" env XDG_DATA_HOME="$log_dir/p4c-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/p4c_smoke_test.gd
grep -Fq 'P4C PASS' "$log_dir/p4c.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/mine1b.log" env XDG_DATA_HOME="$log_dir/mine1b-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/mine1b_smoke_test.gd
grep -Fq 'MINE1B PASS' "$log_dir/mine1b.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/w2.log" env XDG_DATA_HOME="$log_dir/w2-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/w2_smoke_test.gd
grep -Fq 'W2 PASS' "$log_dir/w2.log"
GODOT_TEST_TIMEOUT_SECONDS=1500 run_checked "$log_dir/w3.log" env XDG_DATA_HOME="$log_dir/w3-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/w3_smoke_test.gd
grep -Fq 'W3 PASS' "$log_dir/w3.log"

GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/name1.log" env XDG_DATA_HOME="$log_dir/name1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/name1_smoke_test.gd
grep -Fq 'NAME1 PASS' "$log_dir/name1.log"
GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/ui1.log" env XDG_DATA_HOME="$log_dir/ui1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/ui1_smoke_test.gd
grep -Fq 'UI1 PASS' "$log_dir/ui1.log"

GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/proc4c.log" env XDG_DATA_HOME="$log_dir/proc4c-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/proc4c_smoke_test.gd
grep -Fq 'PROC4C PASS' "$log_dir/proc4c.log"

GODOT_TEST_TIMEOUT_SECONDS=900 run_checked "$log_dir/proc5c.log" env XDG_DATA_HOME="$log_dir/proc5c-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/proc5c_smoke_test.gd
grep -Fq 'PROC5C PASS' "$log_dir/proc5c.log"

GODOT_TEST_TIMEOUT_SECONDS=240 run_checked "$log_dir/guide1.log" env XDG_DATA_HOME="$log_dir/guide1-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/guide1_smoke_test.gd
grep -Fq 'GUIDE1 PASS' "$log_dir/guide1.log"

GODOT_TEST_TIMEOUT_SECONDS=600 run_checked "$log_dir/ui2.log" env XDG_DATA_HOME="$log_dir/ui2-data" "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script res://tests/ui2_smoke_test.gd
grep -Fq 'UI2 PASS' "$log_dir/ui2.log"
