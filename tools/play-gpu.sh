#!/usr/bin/env bash
# Test-play launcher that uses the host GPU under WSLg.
# WSLg defaults to llvmpipe (CPU rendering). Mesa's D3D12 Gallium driver routes
# OpenGL to the Windows GPU, so this runs the Compatibility (OpenGL) renderer.
# Forward+ needs Vulkan, which WSL only offers through llvmpipe here; use a
# native Windows build to review Forward+ visuals (docs/godot/M2G.md).
set -euo pipefail
source "$(dirname "$0")/common.sh"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/build-godot.sh"
"$PROJECT_ROOT/tools/import-godot.sh"

if [[ -e /dev/dxg && -d /usr/lib/wsl/lib ]]; then
  export GALLIUM_DRIVER=d3d12
  export LD_LIBRARY_PATH="/usr/lib/wsl/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
else
  echo "WSL GPU (/dev/dxg) not found; falling back to the default driver." >&2
fi

# The game has no sound yet. Without libpulse0, Godot's ALSA driver fails to
# open a device and prints errors before falling back to silence, so ask for
# the silent driver directly. When sound is added: `sudo apt install libpulse0`
# (WSLg provides PULSE_SERVER) and drop this flag.
exec "$godot_binary" --path "$PROJECT_ROOT/game" --rendering-driver opengl3 --audio-driver Dummy "$@"
