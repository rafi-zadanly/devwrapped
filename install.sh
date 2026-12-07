#!/bin/sh
# Install the latest devwrapped release on macOS or Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/rafi-zadanly/devwrapped/main/install.sh | sh
#
# Set DEVWRAPPED_INSTALL_DIR to choose the folder (default: ~/.local/bin).
set -eu

repo="rafi-zadanly/devwrapped"
dir="${DEVWRAPPED_INSTALL_DIR:-$HOME/.local/bin}"

fail() {
    echo "devwrapped install: $*" >&2
    exit 1
}

case "$(uname -s)" in
    Darwin) os="apple-darwin" ;;
    Linux) os="unknown-linux-musl" ;;
    *) fail "unsupported system $(uname -s). On Windows, use install.ps1." ;;
esac
case "$(uname -m)" in
    x86_64 | amd64) arch="x86_64" ;;
    arm64 | aarch64) arch="aarch64" ;;
    *) fail "unsupported CPU $(uname -m)" ;;
esac
# An Intel shell on Apple silicon (Rosetta) still gets the native build.
if [ "$os" = "apple-darwin" ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = "1" ]; then
    arch="aarch64"
fi

asset="devwrapped-$arch-$os.tar.gz"
url="https://github.com/$repo/releases/latest/download"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading ${asset}..."
curl -fsSL "$url/$asset" -o "$tmp/$asset" || fail "download failed: $url/$asset"
curl -fsSL "$url/SHA256SUMS" -o "$tmp/SHA256SUMS" || fail "download failed: $url/SHA256SUMS"

expected="$(grep " $asset\$" "$tmp/SHA256SUMS" | cut -d ' ' -f 1)"
if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$tmp/$asset" | cut -d ' ' -f 1)"
else
    actual="$(shasum -a 256 "$tmp/$asset" | cut -d ' ' -f 1)"
fi
[ -n "$expected" ] && [ "$expected" = "$actual" ] || fail "checksum mismatch for $asset"

tar xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$dir"
install -m 755 "$tmp/devwrapped-$arch-$os/devwrapped" "$dir/devwrapped"
echo "Installed devwrapped to $dir/devwrapped"

case ":$PATH:" in
    *":$dir:"*) echo "Run: devwrapped" ;;
    *) echo "Add $dir to your PATH, then run: devwrapped" ;;
esac
