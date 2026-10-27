#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/build-godot.sh"
"$PROJECT_ROOT/tools/import-godot.sh"
exec "$godot_binary" --path "$PROJECT_ROOT/game" "$@"
