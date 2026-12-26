#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --locked --release
bin="${CARGO_TARGET_DIR:-target}/release/sxournal"
version=$(sed -n 's/^version = "\([^"]*\)".*$/\1/p' Cargo.toml)
arch=$(dpkg --print-architecture)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
assets=packaging/ubuntu
desktop-file-validate "$assets/sxournal.desktop"
install -Dm755 "$bin" "$stage/usr/bin/sxournal"
strip --strip-unneeded "$stage/usr/bin/sxournal"
install -Dm644 README.md "$stage/usr/share/doc/sxournal/README.md"
install -Dm644 "$assets/sxournal.desktop" "$stage/usr/share/applications/sxournal.desktop"
install -Dm644 "$assets/sxournal.svg" "$stage/usr/share/icons/hicolor/scalable/apps/sxournal.svg"
install -Dm644 "$assets/sxournal.xml" "$stage/usr/share/mime/packages/sxournal.xml"
mkdir -p "$stage/DEBIAN" target/dist
chmod 755 "$stage"
cat > "$stage/DEBIAN/control" <<EOF
Package: sxournal
Version: $version-1
Section: editors
Priority: optional
Architecture: $arch
Maintainer: SXournal <samuelxs@users.noreply.github.com>
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Depends: libc6 (>= 2.39), libgcc-s1, libgtk-3-0t64, libgl1, libegl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon-x11-0, libwayland-client0, poppler-utils, shared-mime-info, curl, ca-certificates, pkexec
Recommends: libgl1-mesa-dri, fonts-dejavu-core
Description: Handwriting and PDF annotation notebook
 Draw, highlight, type and move annotations using configurable mouse buttons.
 Includes linked Xournal files and local crash recovery.
EOF
out="target/dist/sxournal_${version}-1_${arch}.deb"
dpkg-deb --root-owner-group --build "$stage" "$out"
sha256sum "$out"
