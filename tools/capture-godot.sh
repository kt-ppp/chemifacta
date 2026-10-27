#!/usr/bin/env bash
# Requires a graphical session (WSLg/X11/Wayland). Headless has no framebuffer.
set -euo pipefail
source "$(dirname "$0")/common.sh"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/build-godot.sh"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$PROJECT_ROOT/docs/godot/screenshots"
LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout 90 "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility \
  --script res://tests/capture.gd -- "$PROJECT_ROOT/docs/godot/screenshots"
