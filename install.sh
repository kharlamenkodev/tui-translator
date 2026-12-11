#!/bin/sh
set -eu

# One-line installer for `tran`.
# Usage: curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/tui-translator/main/install.sh | bash

owner="kharlamenkodev"
repo="tui-translator"
install_dir="${TRAN_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)/$(uname -m)" in
Linux/x86_64 | Linux/amd64) asset="tran-linux-x86_64" ;;
Darwin/arm64 | Darwin/aarch64) asset="tran-darwin-arm64" ;;
Darwin/x86_64 | Darwin/amd64)
  echo "tran-install: Intel Macs are not supported (Apple Silicon only)" >&2
  exit 1
  ;;
*)
  echo "tran-install: unsupported platform '$(uname -s)/$(uname -m)'" >&2
  exit 1
  ;;
esac

tag="$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$owner/$repo/releases/latest" 2>/dev/null || true)"
tag="${tag#*releases/tag/}"
if [ -z "$tag" ]; then
  echo "tran-install: could not resolve the latest release" >&2
  exit 1
fi

base="https://github.com/$owner/$repo/releases/download/$tag"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

echo "tran-install: downloading $base/$asset"
curl -fsSL "$base/$asset" -o "$tmp_dir/tran"
curl -fsSL "$base/SHA256SUMS" -o "$tmp_dir/SHA256SUMS"

expected="$(awk -v f="$asset" '$2 == f { print $1 }' "$tmp_dir/SHA256SUMS")"
if [ -z "$expected" ]; then
  echo "tran-install: no checksum found for $asset" >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "$tmp_dir/tran" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
  actual="$(shasum -a 256 "$tmp_dir/tran" | awk '{ print $1 }')"
else
  echo "tran-install: no sha256 tool found (need sha256sum or shasum)" >&2
  exit 1
fi

if [ "$actual" != "$expected" ]; then
  echo "tran-install: checksum mismatch for $asset (expected $expected, got $actual)" >&2
  exit 1
fi

chmod +x "$tmp_dir/tran"
mkdir -p "$install_dir"
mv "$tmp_dir/tran" "$install_dir/tran"

echo "tran-install: installed $install_dir/tran (version $tag, sha256 verified)"
case ":$PATH:" in
*":$install_dir:"*) ;;
*) echo "tran-install: note - $install_dir is not on your PATH; add it or run: export PATH=\"$install_dir:\$PATH\"" >&2 ;;
esac
