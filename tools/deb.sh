#!/usr/bin/env bash
set -euo pipefail
app=$1
dist=$2
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
arch=$(dpkg --print-architecture)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
lib="$stage/usr/lib/aspa"
icons="$stage/usr/share/icons/hicolor/256x256/apps"
mkdir -p "$stage/DEBIAN" "$stage/usr/bin" "$icons" "$stage/usr/share/applications" "$lib/recognition"
install -m755 "$app/aspa" "$lib/aspa"
install -m755 "$app/aspa-mic" "$stage/usr/bin/aspa-mic"
install -m755 "$app/recognition/aspa-engine" "$lib/recognition/aspa-engine"
install -m644 "$app/recognition/ggml-tiny-q5_1.bin" "$app/recognition/"whisper-*-LICENSE.txt "$lib/recognition/"
install -Dm644 README.md "$stage/usr/share/doc/aspa/README.md"
install -m644 LICENSE "$stage/usr/share/doc/aspa/copyright"
install -m644 BUILD.md LICENSE "$stage/usr/share/doc/aspa/"
ln -s ../lib/aspa/aspa "$stage/usr/bin/aspa"
install -m644 assets/aspa.desktop "$stage/usr/share/applications/aspa.desktop"

# The first directory entry contains the original 256px PNG.
length=$(od -An -tu4 -j14 -N4 assets/Aspa.ico | tr -d ' ')
offset=$(od -An -tu4 -j18 -N4 assets/Aspa.ico | tr -d ' ')
dd if=assets/Aspa.ico of="$icons/aspa.png" bs=1 skip="$offset" count="$length" status=none
cat > "$stage/DEBIAN/control" <<EOF
Package: aspa
Version: $version
Architecture: $arch
Maintainer: Aspa <aspa@localhost>
Section: sound
Priority: optional
Depends: libc6 (>= 2.36), libgcc-s1, libstdc++6, libgl1, libegl1, libx11-6, libx11-xcb1, libxkbcommon0, libxkbcommon-x11-0, libxcursor1, libxrandr2, libxi6, libwayland-client0, libwayland-egl1, libwayland-cursor0, pulseaudio-utils (>= 16), espeak-ng, ca-certificates, fonts-dejavu-core
Description: Speech translation and live captions
 Translate speech and text between Portuguese, English and Russian.
 Read captions during calls and videos or hear the translation aloud.
EOF
dpkg-deb --root-owner-group -Zgzip -z5 --build "$stage" "$dist/aspa_${version}_${arch}.deb"
