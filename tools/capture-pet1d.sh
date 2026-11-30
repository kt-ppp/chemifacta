#!/usr/bin/env bash
# PET1d review: the PET1d smoke test run with rendering at 1280x720 saves
# docs/godot/pet1d-*.png (the lamp oil comparison, the refinery form, its day,
# the market, sale and off-spec states, PET1e's cracked comparison, form and
# cracking day, the send window with a well's crude and the home refinery on
# it, the shale retort form and day, the shale oil comparison and the map).
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-pet1d.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout "${PET1D_CAPTURE_TIMEOUT_SECONDS:-3600}" "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
  --script res://tests/pet1d_smoke_test.gd -- "$out" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -Fq 'PET1D PASS' "$capture_log"
