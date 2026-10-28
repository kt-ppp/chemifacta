#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-normal}" in
  normal|light) region_quality="${1:-normal}" ;;
  *) echo 'Usage: tools/capture-region.sh [normal|light]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
region_log="$(mktemp)"
region_data="$(mktemp -d)"
trap 'rm -f "$region_log"; rm -rf "$region_data"' EXIT
if ! XDG_DATA_HOME="$region_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 240 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --audio-driver Dummy --rendering-method gl_compatibility \
  --script res://scripts/region_capture.gd -- "$PROJECT_ROOT/docs/godot/screenshots" "$region_quality" >"$region_log" 2>&1; then
  cat "$region_log"
  exit 1
fi
cat "$region_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$region_log"; then exit 1; fi
grep -q 'M10G CAPTURE PASS' "$region_log"
