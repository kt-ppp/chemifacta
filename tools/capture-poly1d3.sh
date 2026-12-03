#!/usr/bin/env bash
# POLY1d-3 review: the POLY1d-3 smoke tests run with rendering at 1280x720 save
# docs/godot/poly1d3-*.png: the regenerated cellulose tab of the polymer screen
# (poly1d3-bench-*.png) and the cellulose works, comparisons and
# markets (poly1d3-*.png).
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-poly1d3.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
capture() {
  local script="$1" marker="$2"
  if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout "${POLY1D3_CAPTURE_TIMEOUT_SECONDS:-3600}" "$godot_binary" \
    --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
    --script "$script" -- "$out" >"$capture_log" 2>&1; then
    cat "$capture_log"
    exit 1
  fi
  cat "$capture_log"
  if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
  grep -Fq "$marker" "$capture_log"
}
capture res://tests/poly1d3_smoke_test.gd 'POLY1D3 PASS'
capture res://tests/poly1d3w_smoke_test.gd 'POLY1D3W PASS'
