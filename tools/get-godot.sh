#!/usr/bin/env bash
# Download the official standard editor; nothing is installed system-wide.
set -euo pipefail
version=4.7.2
case "$(uname -s)/$(uname -m)" in
  Linux/x86_64) platform=linux.x86_64; checksum=9aa00f7a605200940bce3027a567b782f49bd8e940dd06ae9e987bd65aee1b1467edd56ed84fcdcbdd44354bf613bdbb4e5d2913e925850368e150c59ed54c65 ;;
  Linux/aarch64) platform=linux.arm64; checksum=dd59918da086bd49bde2f5450b5e567ff8650cbde9abbd7b8f4ca1197ff8c609baa38834666d032deafb47099078d7822279e2a0e06e5665745468f26533e7e2 ;;
  *) echo 'This downloader supports Linux x86_64/arm64. See docs/godot/M2G.md for Windows.' >&2; exit 1 ;;
esac
install_dir="${CHEMIFACTA_GODOT_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/chemifacta/godot}/$version"
binary="$install_dir/Godot_v${version}-stable_${platform}"
if [[ -n "${GODOT_BIN:-}" ]]; then
  binary="$GODOT_BIN"
elif [[ ! -x "$binary" ]]; then
  command -v curl >/dev/null
  command -v python3 >/dev/null
  mkdir -p "$install_dir"
  download_dir="$(mktemp -d "$install_dir/download.XXXXXX")"
  trap 'rm -rf "$download_dir"' EXIT
  archive="Godot_v${version}-stable_${platform}.zip"
  curl --fail --location --retry 3 --output "$download_dir/$archive" \
    "https://github.com/godotengine/godot/releases/download/${version}-stable/$archive" >&2
  python3 - "$download_dir/$archive" "$checksum" "$download_dir" "$(basename "$binary")" <<'PY'
import hashlib, pathlib, sys, zipfile
archive, expected, destination, binary = sys.argv[1:]
if hashlib.sha512(pathlib.Path(archive).read_bytes()).hexdigest() != expected:
    raise SystemExit("Godot archive SHA-512 mismatch; refusing to extract")
with zipfile.ZipFile(archive) as bundle:
    # Extract only the expected executable, never arbitrary archive paths.
    pathlib.Path(destination, binary).write_bytes(bundle.read(binary))
PY
  chmod +x "$download_dir/$(basename "$binary")"
  mv "$download_dir/$(basename "$binary")" "$binary"
fi
if [[ "$("$binary" --version)" != "$version.stable."* ]]; then
  echo "Expected Godot $version stable: $binary" >&2
  exit 1
fi
printf '%s\n' "$binary"
