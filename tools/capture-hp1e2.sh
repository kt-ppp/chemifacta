#!/usr/bin/env bash
# HP1e-2 review: the HP1e-2 smoke test run with rendering at 1280x720 saves
# docs/godot/hp1e2-*.png (the build form, the nitre order, the retort and oxidation
# works, the lead chamber's choice, the market and sale, the two location
# comparisons and the map).
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-hp1e2.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout "${HP1E2_CAPTURE_TIMEOUT_SECONDS:-3600}" "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
  --script res://tests/hp1e2_smoke_test.gd -- "$out" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -Fq 'HP1E2 PASS' "$capture_log"
