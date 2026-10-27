#!/usr/bin/env bash
# Actual Godot viewport captures; requires a graphical display.
set -euo pipefail
source "$(dirname "$0")/common.sh"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/build-godot.sh"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
capture_log="$(mktemp)"
trap 'rm -f "$capture_log"' EXIT
if ! LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 90 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility \
  --script res://tests/capture_challenge.gd -- "$PROJECT_ROOT/docs/godot/screenshots" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
