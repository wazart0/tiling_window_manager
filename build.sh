#!/bin/bash
# Build script for TWMX

set -e

echo "Building TWMX (Tiling Window Manager for X11)..."

# Check if cargo is installed
if ! command -v cargo &> /dev/null; then
    echo "Error: cargo is not installed. Please install Rust from https://rustup.rs/"
    exit 1
fi

# Build in release mode
cargo build --release

echo ""
echo "Build successful!"
echo "Binary location: target/release/twmx"
echo ""
echo "To install, run:"
echo "  sudo cp target/release/twmx /usr/local/bin/"
echo ""
echo "Or use cargo install:"
echo "  cargo install --path ."
