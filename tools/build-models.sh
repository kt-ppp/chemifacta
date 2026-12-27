#!/usr/bin/env bash
# Sculta の Z 上向き（m）から GLB の Y 上向き（m）へ。共通部は定義だけ。
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C
B=$(tools/get-sculta.sh)
mkdir -p game/assets/models
for src in art/models/*.sculta; do
    name=$(basename "$src" .sculta)
    cat art/models/common.inc "$src" | "$B" eval --scene --strict --smooth 0 \
        --out "game/assets/models/$name.glb" - >/dev/null
    echo "$name"
done
