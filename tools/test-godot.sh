#!/usr/bin/env bash
# Complete fresh-checkout pipeline: download -> build -> import -> GDScript tests.
# Supports running a single suite (or comma-separated / repeated suites):
#   tools/test-godot.sh --only <name>
#   tools/test-godot.sh --list
set -euo pipefail
source "$(dirname "$0")/common.sh"

declare -a ONLY_SUITES=()
LIST_ONLY=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --only)
      [[ $# -ge 2 ]] || { echo 'Error: --only requires a suite name.' >&2; exit 2; }
      IFS=',' read -ra _parts <<< "$2"
      ONLY_SUITES+=("${_parts[@]}")
      shift 2
      ;;
    --only=*)
      IFS=',' read -ra _parts <<< "${1#--only=}"
      ONLY_SUITES+=("${_parts[@]}")
      shift
      ;;
    --list)
      LIST_ONLY=1
      shift
      ;;
    -h|--help)
      echo 'Usage: tools/test-godot.sh [--only <suite>[,<suite>...]] [--list]'
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      echo 'Usage: tools/test-godot.sh [--only <suite>[,<suite>...]] [--list]' >&2
      exit 2
      ;;
  esac
done

VALID_SUITES=(
  check-ui-text
  text test lab notebook challenge
  facility-data facility-view process process-view
  process-shutdown
  process-shutdown-ref-release process-shutdown-runner-close process-shutdown-node-free
  process-shutdown-scene-switch process-shutdown-app-quit
  region mdl1 ter1 location sandbox-1 sandbox-2 sandbox-3 m14 sx1 ops1 t1b
  r1 r2 ch1c1 ch1c2 ch1c2_1 r3b r3c p4a p4b p4c mine1b w2 w3
  name1 ui1 proc4c proc5c ui2 acid2d1 acid2d2 acid2e elec2d pet1b econ2b2 hp1d hp1e2 hp1e3 hp1f1 hp1f2 hp1f21 hp1f22 n2d pet1c2 pet1d org1f2 poly1e poly1c3 poly1c3w poly1d3 poly1d3w ferm13 ferm13w txt2 txt3 txt45 txt6 met3s met2s met2s2 met3s2 met4s met5s ferm2s adv1s nuc1s ferm3s fix9s res2s res3s tut1s tut2 ph1d ph3 perf4 ui4
)

if (( LIST_ONLY )); then
  printf '%s\n' "${VALID_SUITES[@]}"
  exit 0
fi

is_valid_suite() {
  local target="$1" item
  for item in "${VALID_SUITES[@]}"; do
    [[ "$item" == "$target" ]] && return 0
  done
  return 1
}

if (( ${#ONLY_SUITES[@]} > 0 )); then
  for req in "${ONLY_SUITES[@]}"; do
    if ! is_valid_suite "$req"; then
      echo "Unknown suite '$req'. Run 'tools/test-godot.sh --list' for valid names." >&2
      exit 2
    fi
  done
fi

should_run() {
  local name="$1" req
  (( ${#ONLY_SUITES[@]} == 0 )) && return 0
  for req in "${ONLY_SUITES[@]}"; do
    if [[ "$req" == "$name" ]] || [[ "$req" == "process-shutdown" && "$name" == process-shutdown-* ]]; then
      return 0
    fi
  done
  return 1
}

# Logs and test saves go to RAM when available (/dev/shm), not the SSD.
log_dir="$(mktemp -d -p "$( [[ -d /dev/shm && -w /dev/shm ]] && echo /dev/shm || echo "${TMPDIR:-/tmp}")" chemifacta-godot-tests.XXXXXX)"
timings_file="$log_dir/timings.tsv"
suite_start_epoch="$EPOCHREALTIME"
cleanup() {
  if [[ -f "${timings_file:-}" ]]; then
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
run_checked() {
  local log_file="$1"
  shift
  local name
  name="$(basename "$log_file" .log)"
  local time_file="$log_dir/$name.time"
  # Godot can return 0 even after a GDScript parse error; inspect both signals.
  # The limit is a hang guard. GODOT_TEST_TIMEOUT_SCALE (default 3) leaves room
  # for runs that the disk governor (.private/orca/io-governor.sh) pauses.
  local limit=$(( ${GODOT_TEST_TIMEOUT_SECONDS:-90} * ${GODOT_TEST_TIMEOUT_SCALE:-3} ))
  if ! /usr/bin/time -f "%e\t%U\t%S\t%M" -o "$time_file" timeout "$limit" "$@" >"$log_file" 2>&1; then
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
run_suite() {
  local name="$1" marker="$2" xdg_sub="$3" timeout_s="$4" script_path="$5"
  shift 5
  should_run "$name" || return 0
  GODOT_TEST_TIMEOUT_SECONDS="$timeout_s" run_checked "$log_dir/$name.log" \
    env XDG_DATA_HOME="$log_dir/$xdg_sub" \
    "$godot_binary" --headless --path "$PROJECT_ROOT/game" --script "$script_path" "$@"
  grep -Fq "$marker" "$log_dir/$name.log"
}

if should_run check-ui-text; then
  run_step_timed check-ui-text python3 "$PROJECT_ROOT/tools/check-ui-text.py"
fi
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
# Skip Godot binary build/import only when solely running check-ui-text.
# GODOT_TEST_SKIP_BUILD=1: the build and the import were just done (by an earlier
# run of this script), so several runs with different --only can go side by side:
# each keeps its logs and saves in a folder of its own.
if [[ "${GODOT_TEST_SKIP_BUILD:-0}" != 1 ]] && { ! (( ${#ONLY_SUITES[@]} == 1 )) || [[ "${ONLY_SUITES[0]}" != "check-ui-text" ]]; }; then
  run_step_timed build-godot "$PROJECT_ROOT/tools/build-godot.sh"
  run_checked "$log_dir/import.log" "$PROJECT_ROOT/tools/import-godot.sh"
fi

run_suite text          'T1 TEXT PASS'      data  90 res://tests/text_catalog_test.gd
run_suite test          'M2-G PASS'         data  90 res://tests/smoke_test.gd
run_suite lab           'M5 PASS'           data  90 res://tests/lab_smoke_test.gd
run_suite notebook      'M5.2 PASS'         data  90 res://tests/notebook_smoke_test.gd
run_suite challenge     'M6-UI PASS'        data  90 res://tests/challenge_smoke_test.gd
run_suite facility-data 'M8 DATA PASS'      data  90 res://scripts/facility_test.gd
run_suite facility-view 'M8 VIEW PASS'      data  90 res://scripts/facility_view_test.gd
run_suite process       'M9 PROCESS PASS'   data  90 res://scripts/process_test.gd
run_suite process-view  'M9 VIEW PASS'      data  90 res://scripts/process_view_test.gd
# Verify process exit as well as the marker: the old detached worker could
# segfault after printing PASS while the GDExtension library was unloading.
for shutdown_case in ref-release runner-close node-free scene-switch app-quit; do
  run_suite "process-shutdown-$shutdown_case" "M9.1 SHUTDOWN PASS $shutdown_case " data 90 res://scripts/process_shutdown_test.gd -- "--case=$shutdown_case"
done
run_suite region        'M10G PASS'         data        90 res://scripts/region_test.gd
run_suite mdl1          'MDL1 PASS'         mdl1-data   90 res://tests/mdl1_smoke_test.gd
run_suite ter1          'TER1 PASS'         ter1-data   90 res://tests/ter1_smoke_test.gd
run_suite location      'M12UI PASS'        data        90 res://scripts/location_test.gd
run_suite sandbox-1     'S SANDBOX 1 PASS'  sandbox1-data 600 res://tests/sandbox_1_smoke_test.gd
run_suite sandbox-2     'S SANDBOX 2 PASS'  sandbox2-data 600 res://tests/sandbox_2_smoke_test.gd
run_suite sandbox-3     'S SANDBOX 3 PASS'  sandbox3-data 600 res://tests/sandbox_3_smoke_test.gd
run_suite m14           'M14 PASS'          m14-data    600 res://tests/m14_smoke_test.gd
run_suite sx1           'SX1 PASS'          sx1-data    600 res://tests/sx1_smoke_test.gd
run_suite ops1          'OPS1 PASS'         ops1-data   600 res://tests/ops1_smoke_test.gd
run_suite t1b           'T1B PASS'          t1b-data    600 res://tests/t1b_smoke_test.gd
run_suite r1            'R1 PASS'           r1-data     600 res://tests/r1_smoke_test.gd
run_suite r2            'R2 PASS'           r2-data     600 res://tests/r2_smoke_test.gd
run_suite ch1c1         'CH1C1 PASS'        ch1c1-data  600 res://tests/ch1c1_smoke_test.gd
run_suite ch1c2         'CH1C2 PASS'        ch1c2-data  900 res://tests/ch1c2_smoke_test.gd
run_suite ch1c2_1       'CH1C2_1 PASS'      ch1c2_1-data 600 res://tests/ch1c2_1_smoke_test.gd
run_suite r3b           'R3B PASS'          r3b-data    900 res://tests/r3b_smoke_test.gd
run_suite r3c           'R3C PASS'          r3c-data    900 res://tests/r3c_smoke_test.gd
run_suite p4a           'P4A PASS'          p4a-data    900 res://tests/p4a_smoke_test.gd
run_suite p4b           'P4B PASS'          p4b-data    900 res://tests/p4b_smoke_test.gd
run_suite p4c           'P4C PASS'          p4c-data    900 res://tests/p4c_smoke_test.gd
run_suite mine1b        'MINE1B PASS'       mine1b-data 900 res://tests/mine1b_smoke_test.gd
run_suite w2            'W2 PASS'           w2-data     900 res://tests/w2_smoke_test.gd
run_suite w3            'W3 PASS'           w3-data    1500 res://tests/w3_smoke_test.gd
run_suite name1         'NAME1 PASS'        name1-data  600 res://tests/name1_smoke_test.gd
run_suite ui1           'UI1 PASS'          ui1-data    900 res://tests/ui1_smoke_test.gd
run_suite proc4c        'PROC4C PASS'       proc4c-data 900 res://tests/proc4c_smoke_test.gd
run_suite proc5c        'PROC5C PASS'       proc5c-data 900 res://tests/proc5c_smoke_test.gd
run_suite ui2           'UI2 PASS'          ui2-data    600 res://tests/ui2_smoke_test.gd
run_suite acid2d1       'ACID2D1 PASS'      acid2d1-data 600 res://tests/acid2d1_smoke_test.gd
run_suite acid2d2       'ACID2D2 PASS'      acid2d2-data 600 res://tests/acid2d2_smoke_test.gd
run_suite acid2e        'ACID2E PASS'       acid2e-data  600 res://tests/acid2e_smoke_test.gd
run_suite elec2d        'ELEC2D PASS'       elec2d-data  600 res://tests/elec2d_smoke_test.gd
run_suite pet1b         'PET1B PASS'        pet1b-data  120 res://tests/pet1b_panel_test.gd
run_suite econ2b2       'ECON2B2 PASS'      econ2b2-data 600 res://tests/econ2b2_smoke_test.gd
run_suite hp1d          'HP1D PASS'         hp1d-data    900 res://tests/hp1d_smoke_test.gd
run_suite hp1e2         'HP1E2 PASS'        hp1e2-data   900 res://tests/hp1e2_smoke_test.gd
run_suite hp1e3         'HP1E3 PASS'        hp1e3-data   900 res://tests/hp1e3_smoke_test.gd
run_suite hp1f1         'HP1F1 PASS'        hp1f1-data   900 res://tests/hp1f1_smoke_test.gd
run_suite hp1f2         'HP1F2 PASS'        hp1f2-data   900 res://tests/hp1f2_smoke_test.gd
run_suite hp1f21        'HP1F21 PASS'       hp1f21-data  900 res://tests/hp1f21_smoke_test.gd
run_suite hp1f22        'HP1F22 PASS'       hp1f22-data  1800 res://tests/hp1f22_smoke_test.gd
run_suite n2d           'N2D PASS'          n2d-data    900 res://tests/n2d_smoke_test.gd
run_suite pet1c2        'PET1C2 PASS'       pet1c2-data 900 res://tests/pet1c2_smoke_test.gd
run_suite pet1d         'PET1D PASS'        pet1d-data  900 res://tests/pet1d_smoke_test.gd
run_suite org1f2        'ORG1F2 PASS'       org1f2-data 900 res://tests/org1f2_smoke_test.gd
run_suite poly1e        'POLY1E PASS'       poly1e-data 900 res://tests/poly1e_smoke_test.gd
run_suite poly1c3       'POLY1C3 PASS'      poly1c3-data 900 res://tests/poly1c3_smoke_test.gd
run_suite poly1c3w      'POLY1C3W PASS'     poly1c3w-data 900 res://tests/poly1c3w_smoke_test.gd
run_suite poly1d3       'POLY1D3 PASS'      poly1d3-data 900 res://tests/poly1d3_smoke_test.gd
run_suite poly1d3w      'POLY1D3W PASS'     poly1d3w-data 900 res://tests/poly1d3w_smoke_test.gd
run_suite ferm13        'FERM13 PASS'       ferm13-data 900 res://tests/ferm13_smoke_test.gd
run_suite ferm13w       'FERM13W PASS'      ferm13w-data 900 res://tests/ferm13w_smoke_test.gd
run_suite txt2          'TXT2 PASS'         txt2-data   600 res://tests/txt2_smoke_test.gd
run_suite txt3          'TXT3 PASS'         txt3-data   600 res://tests/txt3_smoke_test.gd
run_suite txt45         'TXT45 PASS'        txt45-data  600 res://tests/txt45_smoke_test.gd
run_suite txt6          'TXT6 PASS'         txt6-data   600 res://tests/txt6_smoke_test.gd
run_suite met3s         'MET3S PASS'        met3s-data  900 res://tests/met3s_smoke_test.gd
run_suite met2s         'MET2S PASS'        met2s-data  900 res://tests/met2s_smoke_test.gd
run_suite met2s2        'MET2S2 PASS'       met2s2-data 900 res://tests/met2s2_smoke_test.gd
run_suite met3s2        'MET3S2 PASS'       met3s2-data 900 res://tests/met3s2_smoke_test.gd
run_suite met4s         'MET4S PASS'        met4s-data  900 res://tests/met4s_smoke_test.gd
run_suite met5s         'MET5S PASS'        met5s-data  900 res://tests/met5s_smoke_test.gd
run_suite ferm2s        'FERM2S PASS'       ferm2s-data 900 res://tests/ferm2s_smoke_test.gd
run_suite adv1s         'ADV1S PASS'        adv1s-data 900 res://tests/adv1s_smoke_test.gd
run_suite ferm3s        'FERM3S PASS'       ferm3s-data 900 res://tests/ferm3s_smoke_test.gd
run_suite nuc1s         'NUC1S PASS'        nuc1s-data 900 res://tests/nuc1s_smoke_test.gd
run_suite fix9s         'FIX9S PASS'        fix9s-data 900 res://tests/fix9s_smoke_test.gd
run_suite res2s         'RES2S PASS'        res2s-data 900 res://tests/res2s_smoke_test.gd
run_suite res3s         'RES3S PASS'        res3s-data 900 res://tests/res3s_smoke_test.gd
run_suite tut1s         'TUT1S PASS'        tut1s-data 900 res://tests/tut1s_smoke_test.gd
run_suite tut2          'TUT2 PASS'         tut2-data   900 res://tests/tut2_smoke_test.gd
run_suite ph1d          'PH1D PASS'         ph1d-data   900 res://tests/ph1d_smoke_test.gd
run_suite ph3           'PH3 PASS'          ph3-data    900 res://tests/ph3_smoke_test.gd
run_suite perf4         'PERF4 PASS'        perf4-data  600 res://tests/perf4_smoke_test.gd
run_suite ui4           'UI4 PASS'          ui4-data    600 res://tests/ui4_smoke_test.gd
