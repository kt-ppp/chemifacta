#!/usr/bin/env bash
# FERM2S: the FERM2S smoke test run with rendering at 1280x720 saves docs/godot/ferm2s-*.png
# (two bench results, the works form, the location comparisons).
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-ferm2s.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout "${FERM2S_CAPTURE_TIMEOUT_SECONDS:-3600}" "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
  --script res://tests/ferm2s_smoke_test.gd -- "$out" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -Fq 'FERM2S PASS' "$capture_log"
