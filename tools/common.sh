#!/usr/bin/env bash
# Shared by entry points. Does not source or modify shell initialization files.
set -euo pipefail
PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if command -v cargo >/dev/null; then
  CARGO_BIN="$(command -v cargo)"
elif [[ -x "$HOME/.cargo/bin/cargo" ]]; then
  CARGO_BIN="$HOME/.cargo/bin/cargo"
else
  echo 'Rust is required. Install rustup stable with rustfmt and clippy; see docs/godot/M2G.md.' >&2
  exit 1
fi
