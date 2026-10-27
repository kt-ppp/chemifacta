#!/usr/bin/env bash
# Actual 3D viewport captures, no desktop automation or external assets required.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-compatibility}" in
  compatibility) rendering=gl_compatibility; capture_suffix=compatibility ;;
  forward) rendering=forward_plus; capture_suffix=forward ;;
  *) echo 'Usage: tools/capture-facility.sh [compatibility|forward]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
# Reuse the existing extension binary: this scene adds no Rust API.
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 240 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --audio-driver Dummy --rendering-method "$rendering" \
  --script res://scripts/facility_capture.gd -- "$PROJECT_ROOT/docs/godot/screenshots" "$capture_suffix" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -q 'M81 CAPTURE PASS' "$capture_log"
