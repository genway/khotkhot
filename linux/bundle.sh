#!/bin/bash
# Puts khotkhot.deb, khotkhot.rpm and, with "flatpak" as the second word, khotkhot.flatpak in a folder.
# Run `cargo build --release` first. Needs dpkg-deb, rpmbuild, and flatpak-builder with Flathub.
# Usage: linux/bundle.sh <folder> [flatpak]
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p "$1"; out=$(realpath "$1"); id=io.github.genway.khotkhot
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
machine=$(uname -m); deb=$(dpkg --print-architecture)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
root=$work/root
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/khotkhot" "$root/usr/bin/khotkhot"
install -Dm644 linux/$id.desktop -t "$root/usr/share/applications"
install -Dm644 linux/$id.metainfo.xml -t "$root/usr/share/metainfo"
install -Dm644 linux/$id.svg -t "$root/usr/share/icons/hicolor/scalable/apps"
install -Dm644 linux/$id.png -t "$root/usr/share/icons/hicolor/256x256/apps"
# The recordings require these notices when you share the app.
install -d "$root/usr/share/doc/khotkhot"
cat LICENSE NOTICE.md port/THIRD-PARTY.txt sounds/GPL-2.0.txt sounds/GPL-3.0.txt > "$root/usr/share/doc/khotkhot/copyright"
chmod 644 "$root/usr/share/doc/khotkhot/copyright"
about="Mechanical keyboard sounds for every program"

mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<C
Package: khotkhot
Version: $version
Architecture: $deb
Maintainer: GenWay <34087921+genway@users.noreply.github.com>
Homepage: https://github.com/genway/khotkhot
Section: sound
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35)
Recommends: libpulse0, pulseaudio-utils, curl, xdg-utils, xdg-desktop-portal
Description: $about
 Plays the sound of a mechanical keyboard for each key, in stereo, and shows
 the keys you press on the screen. All sounds are inside.
C
dpkg-deb --root-owner-group -Zxz --build "$root" "$out/khotkhot_${version}_$deb.deb"
rm -r "$root/DEBIAN"

cat > "$work/khotkhot.spec" <<C
Name: khotkhot
Version: $version
Release: 1
Summary: $about
License: MIT AND GPL-2.0-only AND GPL-3.0-only AND CC0-1.0
URL: https://github.com/genway/khotkhot
Recommends: pulseaudio-libs, pulseaudio-utils, curl, xdg-utils, xdg-desktop-portal
%global __os_install_post %{nil}
%global _build_id_links none
%description
Plays the sound of a mechanical keyboard for each key, in stereo, and shows
the keys you press on the screen. All sounds are inside.
%install
cp -a $root/. %{buildroot}/
%files
%defattr(-,root,root)
/usr/bin/khotkhot
/usr/share/applications/$id.desktop
/usr/share/metainfo/$id.metainfo.xml
/usr/share/icons/hicolor/*/apps/$id.*
%license /usr/share/doc/khotkhot/copyright
C
rpmbuild --quiet -bb --target "$machine" --define "_topdir $work/rpm" --define "_rpmdir $out" --define "_rpmfilename khotkhot-$version-1.$machine.rpm" "$work/khotkhot.spec"

if [ "${2:-}" = flatpak ]; then
  cp -r "$root/usr" "$work/files"
  sed "s|FILES|$work/files|" linux/$id.yml > "$work/$id.yml"
  flatpak-builder --force-clean --state-dir="$work/state" --repo="$work/repo" "$work/build" "$work/$id.yml"
  flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo "$work/repo" "$out/khotkhot-$version-$machine.flatpak" $id
fi
ls -la "$out"
