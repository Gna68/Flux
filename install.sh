#!/usr/bin/env sh
# Build Flux in release mode and install it to ~/.local/bin (or $PREFIX/bin).
set -eu

PREFIX="${PREFIX:-$HOME/.local}"

if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found. Install Rust first: https://rustup.rs" >&2
    exit 1
fi

cargo build --release
install -Dm755 target/release/flux "$PREFIX/bin/flux"
echo "Installed flux to $PREFIX/bin/flux"

case ":$PATH:" in
    *":$PREFIX/bin:"*) ;;
    *) echo "note: $PREFIX/bin is not in your PATH" ;;
esac
