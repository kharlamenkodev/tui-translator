#!/bin/sh
set -eu

# One-line installer for `tran`.
# Usage: curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/tui-translator/main/install.sh | bash

owner="kharlamenkodev"
repo="tui-translator"
install_dir="${TRAN_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
Linux) ;;
*)
  echo "tran-install: unsupported OS '$(uname -s)' (only Linux is currently supported)" >&2
  exit 1
  ;;
esac

case "$(uname -m)" in
x86_64 | amd64) asset="tran-linux-x86_64" ;;
*)
  echo "tran-install: unsupported architecture '$(uname -m)' (only x86_64 is currently built)" >&2
  exit 1
  ;;
esac

tag="$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$owner/$repo/releases/latest" 2>/dev/null || true)"
tag="${tag#*releases/tag/}"
if [ -z "$tag" ]; then
  echo "tran-install: could not resolve the latest release" >&2
  exit 1
fi

url="https://github.com/$owner/$repo/releases/download/$tag/$asset"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

echo "tran-install: downloading $url"
curl -fsSL "$url" -o "$tmp_dir/tran"
chmod +x "$tmp_dir/tran"
mkdir -p "$install_dir"
mv "$tmp_dir/tran" "$install_dir/tran"

echo "tran-install: installed $install_dir/tran (version $tag)"
case ":$PATH:" in
*":$install_dir:"*) ;;
*) echo "tran-install: note - $install_dir is not on your PATH; add it or run: export PATH=\"$install_dir:\$PATH\"" >&2 ;;
esac
