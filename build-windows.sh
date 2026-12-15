#!/bin/bash
# Builds Teleprompter.exe in this folder, from a Mac.
# Needs: brew install mingw-w64 && rustup target add x86_64-pc-windows-gnu
set -euo pipefail
cd "$(dirname "$0")"

# Keep your home folder's name out of the finished program.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"

target=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --release --target "$target"
cp "target/$target/release/teleprompter.exe" Teleprompter.exe
echo "Built $PWD/Teleprompter.exe"
