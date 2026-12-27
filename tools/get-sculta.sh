#!/usr/bin/env bash
# Download the pinned Sculta release (formerly "Forma"), the headless modeller that
# builds art/models/*.sculta into GLB. A build tool only: it is not shipped with the game.
# https://github.com/wrong-nebula/sculta (GPL-3.0). Nothing is installed system-wide.
set -euo pipefail
version=0.5.1
case "$(uname -s)/$(uname -m)" in
  Linux/x86_64) asset=sculta-linux-x86_64-musl; checksum=21dab1a66b001a521b266c1b82877d50501f5e684f0ff15185d5ae989104d10d ;;
  *) echo 'Only Linux x86_64 is pinned here; add the checksum for another platform first.' >&2; exit 1 ;;
esac
install_dir="${CHEMIFACTA_SCULTA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/chemifacta/sculta}/$version"
binary="$install_dir/sculta"
if [[ ! -x "$binary" ]]; then
  mkdir -p "$install_dir"
  download_dir="$(mktemp -d "$install_dir/download.XXXXXX")"
  trap 'rm -rf "${download_dir:?}"' EXIT
  curl --fail --location --silent --show-error --retry 3 --output "$download_dir/a.tar.gz" \
    "https://github.com/wrong-nebula/sculta/releases/download/v${version}/${asset}.tar.gz" >&2
  echo "$checksum  $download_dir/a.tar.gz" | sha256sum --check --quiet >&2
  # Only the command-line program; no server and no MCP.
  tar -xzf "$download_dir/a.tar.gz" -C "$download_dir" --no-same-owner sculta
  mv "$download_dir/sculta" "$binary"
fi
printf '%s\n' "$binary"
