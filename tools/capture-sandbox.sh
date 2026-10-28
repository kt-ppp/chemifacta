#!/usr/bin/env bash
# Native, reproducible sandbox UI captures and viewport bounds checks.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-sandbox.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
# Isolate saves and the no-save title from the player's current workspace.
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 180 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
  --script res://tests/capture_sandbox.gd -- "$PROJECT_ROOT/docs/godot/screenshots" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -Fq 'S3 CAPTURE PASS' "$capture_log"
