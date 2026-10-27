#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/common.sh"
profile=debug
build_flags=()
case "${1:-}" in
  '') ;;
  --release) profile=release; build_flags+=(--release) ;;
  *) echo 'Usage: tools/build-godot.sh [--release]' >&2; exit 1 ;;
esac
case "$(uname -s)/$(uname -m)" in
  Linux/x86_64) architecture=x86_64 ;;
  Linux/aarch64) architecture=arm64 ;;
  *) echo 'This build wrapper supports Linux. Windows commands: docs/godot/M2G.md.' >&2; exit 1 ;;
esac
cd "$PROJECT_ROOT"
"$CARGO_BIN" build --locked --target-dir "$PROJECT_ROOT/target" -p chemifacta-godot "${build_flags[@]}"
destination="$PROJECT_ROOT/game/bin/linux/$architecture/$profile"
mkdir -p "$destination"
# Replace the inode atomically: existing Godot processes may still map the old library.
cp "$PROJECT_ROOT/target/$profile/libchemifacta_godot.so" "$destination/libchemifacta_godot.so.tmp"
mv "$destination/libchemifacta_godot.so.tmp" "$destination/libchemifacta_godot.so"
printf 'Extension: %s/libchemifacta_godot.so\n' "$destination"
