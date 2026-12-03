#!/usr/bin/env bash
# ACID2e review: the ACID2e smoke test run with rendering at 1280x720 saves
# docs/godot/acid2e-*.png (powder magazine, mine blasting, regional inventory
# with explosive orders, and research notebook incident log).
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-acid2e.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout "${ACID2E_CAPTURE_TIMEOUT_SECONDS:-600}" "$godot_binary" \
  --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
  --script res://tests/acid2e_smoke_test.gd -- "$out" >"$capture_log" 2>&1; then
  cat "$capture_log"
  exit 1
fi
cat "$capture_log"
if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
grep -Fq 'ACID2E PASS' "$capture_log"
