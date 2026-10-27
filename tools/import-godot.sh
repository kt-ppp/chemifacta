#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
# Godot 4.7.2 / gdext 0.5.5 can crash at shutdown if an extension is first
# discovered mid-import. Pre-list it so registration happens at engine startup.
# Upstream: https://github.com/godot-rust/gdext/issues/1711
python3 - "$PROJECT_ROOT/game/.godot/extension_list.cfg" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
path.parent.mkdir(parents=True, exist_ok=True)
entries = path.read_text().splitlines() if path.exists() else []
extension = "res://chemifacta.gdextension"
if extension not in entries:
    entries.append(extension)
    path.write_text("\n".join(entries) + "\n")
PY
exec timeout 90 "$godot_binary" --headless --path "$PROJECT_ROOT/game" --editor --import
