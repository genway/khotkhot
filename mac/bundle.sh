#!/bin/bash
# Puts KhotKhot.app and KhotKhot.dmg for every Mac in a folder. Build for both processors first:
#   cargo build --release --target aarch64-apple-darwin
#   cargo build --release --target x86_64-apple-darwin
# Usage: mac/bundle.sh <folder>
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1; app=$out/KhotKhot.app; built=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf "$app" "$out/KhotKhot.dmg"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/khotkhot" "$built"/{aarch64,x86_64}-apple-darwin/release/khotkhot
sed "s/VERSION/$version/" mac/Info.plist > "$app/Contents/Info.plist"
cp mac/khotkhot.icns "$app/Contents/Resources/"
# The recordings require these notices when you share the app.
cat LICENSE NOTICE.md port/THIRD-PARTY.txt sounds/GPL-2.0.txt sounds/GPL-3.0.txt > "$app/Contents/Resources/LICENSES.txt"
# Without a paid account at Apple, this only proves that the app is whole.
codesign --force --sign "${SIGN_AS:--}" --options runtime "$app"
codesign --verify --strict "$app"
place=$(mktemp -d)
cp -R "$app" "$place/"
ln -s /Applications "$place/Applications"
hdiutil create -quiet -volname KhotKhot -srcfolder "$place" -format UDZO "$out/KhotKhot.dmg"
rm -rf "$place"
du -sh "$app" "$out/KhotKhot.dmg"
