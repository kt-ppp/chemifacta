#!/usr/bin/env bash
# Capture the UI4 pictures (docs/design/ui4-progress-bars.md 2.4: the day's bar and the loading
# screen, at 1280x720 and 1920x1080) into .private/shots/ui4 (or the directory given).
set -euo pipefail
source "$(dirname "$0")/common.sh"
out="${1:-$PROJECT_ROOT/.private/shots/ui4}"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
mkdir -p "$out"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
if [[ -e /dev/dxg && -d /usr/lib/wsl/lib ]]; then
  export GALLIUM_DRIVER=d3d12
  export LD_LIBRARY_PATH="/usr/lib/wsl/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
if ! XDG_DATA_HOME="$capture_data" timeout "${UI4_CAPTURE_TIMEOUT_SECONDS:-900}" "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-driver opengl3 --audio-driver Dummy \
  --script res://tests/ui4_smoke_test.gd -- "$out" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -Fq 'UI4 PASS' "$capture_log"
