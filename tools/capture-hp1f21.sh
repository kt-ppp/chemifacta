#!/usr/bin/env bash
# HP1f-2.1 review: the HP1f-2.1 smoke test runs with rendering at 1280x720 and
# saves docs/godot/hp1f21-*.png: the coke-oven gas ammonia comparison, build
# form and works.
set -euo pipefail
source "$(dirname "$0")/common.sh"
case "${1:-}" in
  '') "$PROJECT_ROOT/tools/build-godot.sh" ;;
  --skip-build) ;;
  *) echo 'Usage: tools/capture-hp1f21.sh [--skip-build]' >&2; exit 1 ;;
esac
godot_binary="$("$PROJECT_ROOT/tools/get-godot.sh")"
"$PROJECT_ROOT/tools/import-godot.sh"
out="$PROJECT_ROOT/docs/godot"
capture_log="$(mktemp)"
capture_data="$(mktemp -d)"
trap 'rm -f "$capture_log"; rm -rf "$capture_data"' EXIT
capture() {
  local script="$1" marker="$2"
  if ! XDG_DATA_HOME="$capture_data" LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}" timeout "${HP1F21_CAPTURE_TIMEOUT_SECONDS:-3600}" "$godot_binary" \
    --path "$PROJECT_ROOT/game" --rendering-method gl_compatibility --audio-driver Dummy \
    --script "$script" -- "$out" >"$capture_log" 2>&1; then
    cat "$capture_log"
    exit 1
  fi
  cat "$capture_log"
  if grep -Eq 'SCRIPT ERROR:|ERROR:|FAIL:' "$capture_log"; then exit 1; fi
  grep -Fq "$marker" "$capture_log"
}
capture res://tests/hp1f21_smoke_test.gd 'HP1F21 PASS'
