#!/usr/bin/env bash
# ECON2b-2 review: renders docs/godot/econ2b2-*.png at 1280x720. The market
# and factory shots come from the ECON2B2 smoke test; the fertilizer location
# comparisons (their acid note) from the ACID2D2 test, which prepares them,
# run into a temporary directory in memory so its own images are not rewritten.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-econ2b2.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
extra="$(mktemp -d /dev/shm/econ2b2-capture.XXXXXX)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data" "$extra"' EXIT
render() { # <script> <output dir> <PASS line>
  if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 900 "$godot_binary" \
    --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
    --script "$1" -- "$2" >"$capture_log" 2>&1; then
    cat "$capture_log"
    exit 1
  fi
  cat "$capture_log"
  if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
  grep -Fq "$3" "$capture_log"
}
render res://tests/econ2b2_smoke_test.gd "$out" 'ECON2B2 PASS'
render res://tests/acid2d2_smoke_test.gd "$extra" 'ACID2D2 PASS'
cp "$extra/acid2d2-compare-ssp.png" "$out/econ2b2-location-superphosphate.png"
cp "$extra/acid2d2-compare-as.png" "$out/econ2b2-location-ammonium-sulfate.png"
