#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
location_log="$(mktemp)"
location_data="$(mktemp -d)"
trap 'rm -f "$location_log"; rm -rf "$location_data"' EXIT
if ! XDG_DATA_HOME="$location_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 120 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --audio-driver Dummy --rendering-method gl_compatibility \
  --script res://scripts/location_capture.gd -- "$PROJECT_ROOT/docs/godot/screenshots" >"$location_log" 2>&1; then
  cat "$location_log"
  exit 1
fi
cat "$location_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$location_log"; then exit 1; fi
grep -q 'M12UI CAPTURE PASS' "$location_log"
