#!/usr/bin/env bash
# Rust verification without linking the examples (DISK2, docs/perf/DISK1.md):
#   1. unit + integration tests (one test binary per crate: tests/all/main.rs)
#   2. doc tests
#   3. examples: type-check only (no link, no executables written)
# Prints the number of tests per kind. Run clippy separately:
#   cargo clippy --workspace --all-targets -- -D warnings
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

log_dir="$(mktemp -d -p "$( [[ -d /dev/shm && -w /dev/shm ]] && echo /dev/shm || echo "${TMPDIR:-/tmp}")" chemifacta-rust-tests.XXXXXX)"
trap 'rm -rf "$log_dir"' EXIT

run() {
  local name="$1"
  shift
  echo "== $name: $*"
  if ! "$@" 2>&1 | tee "$log_dir/$name.log"; then return 1; fi
  # pipefail makes a failing cargo fail the pipeline; keep a clear marker.
}

run lib-and-integration cargo test --workspace --lib --tests
run doc cargo test --workspace --doc
echo "== examples: cargo check --workspace --examples"
cargo check --workspace --examples

count() {
  awk '
    /^test result:/ { p += $4; f += $6; i += $8 }
    END { printf "%d passed, %d failed, %d ignored", p, f, i }
  ' "$@"
}
unit_and_integration="$(count "$log_dir/lib-and-integration.log")"
doc="$(count "$log_dir/doc.log")"
total_passed="$(cat "$log_dir"/*.log | awk '/^test result:/ { p += $4 } END { print p + 0 }')"
echo
echo "== test counts"
echo "unit + integration: $unit_and_integration"
echo "doc tests:          $doc"
echo "total passed:       $total_passed"
