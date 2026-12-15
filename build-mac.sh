#!/bin/bash
# Builds Teleprompter.app in this folder.
set -euo pipefail
cd "$(dirname "$0")"

# Keep your home folder's name out of the finished program.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"

cargo build --release
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

swift packaging/icon.swift "$work/icon.png"
mkdir "$work/AppIcon.iconset"
for size in 16 32 128 256 512; do
    sips -z $size $size "$work/icon.png" --out "$work/AppIcon.iconset/icon_${size}x${size}.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) "$work/icon.png" --out "$work/AppIcon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done

app="Teleprompter.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp packaging/Info.plist "$app/Contents/"
cp target/release/teleprompter "$app/Contents/MacOS/"
iconutil -c icns "$work/AppIcon.iconset" -o "$app/Contents/Resources/AppIcon.icns"
xattr -cr "$app"
codesign --force --sign - "$app"
echo "Built $PWD/$app"
