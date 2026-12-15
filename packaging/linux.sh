#!/bin/sh
set -eu
umask 022
binary=${1:-target/release/velora}
dest=${2:-dist}
stage=$(mktemp -d)
chmod 755 "$stage"
mkdir -p "$dest" "$stage/DEBIAN" "$stage/usr/share/applications"
install -Dm755 "$binary" "$stage/usr/bin/velora"
install -Dm644 packaging/velora.svg "$stage/usr/share/icons/hicolor/scalable/apps/velora.svg"
install -Dm644 LICENSE "$stage/usr/share/doc/velora/copyright"
install -Dm644 README.md "$stage/usr/share/doc/velora/README.md"
if [ -f THIRD-PARTY.txt ]; then install -Dm644 THIRD-PARTY.txt "$stage/usr/share/doc/velora/THIRD-PARTY.txt"; fi
cat > "$stage/usr/share/applications/velora.desktop" <<'ENTRY'
[Desktop Entry]
Type=Application
Name=Velora
Exec=velora
Icon=velora
Terminal=false
Categories=Development;IDE;
ENTRY
cat > "$stage/DEBIAN/control" <<META
Package: velora
Version: 0.3.0
Architecture: $(dpkg --print-architecture)
Maintainer: Velora contributors <174584195+Wareeday@users.noreply.github.com>
Depends: libc6 (>= 2.39), libgcc-s1, libgl1, libegl1, libxkbcommon0, libx11-6, libxcb1, libxcursor1, libxi6, libxrandr2, libwayland-client0
Recommends: git
Description: Native Rust code editor with optional AI suggestions
META
dpkg-deb --root-owner-group --build "$stage" "$dest/Velora-0.3-linux-$(dpkg --print-architecture).deb"
