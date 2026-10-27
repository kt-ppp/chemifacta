#!/usr/bin/env bash
# Actual Godot viewport captures; requires a graphical display.
set -euo pipefail
source "$(dirname "$0")/common.sh"
prefix=m6
case "${1:-}" in
  '') ;;
  --prefix)
    if [[ $# -ne 2 || ! "$2" =~ ^[a-zA-Z0-9_-]+$ ]]; then
      echo 'Usage: tools/capture-challenge.sh [--prefix m61]' >&2
      exit 1
    fi
    prefix="$2"
    ;;
  *) echo 'Usage: tools/capture-challenge.sh [--prefix m61]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/build-godot.sh"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
# A fresh save directory makes the no-save title reproducible and keeps user saves intact.
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 90 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility \
  --script res://tests/capture_challenge.gd -- "$PROJECT_ROOT/docs/godot/screenshots" "$prefix" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
