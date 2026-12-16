#!/bin/sh
set -eu
binary=${1:-target/release/velora}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
stage=$(mktemp -d)
mkdir -p "$stage/SOURCES" dist
install -m755 "$binary" "$stage/SOURCES/velora"
cp packaging/velora.desktop packaging/velora.svg README.md LICENSE THIRD-PARTY.txt "$stage/SOURCES/"
rpmbuild -bb --define "_topdir $stage" --define "app_version $version" packaging/velora.spec
cp "$stage"/RPMS/x86_64/velora-*.rpm dist/Velora-Fedora-x86_64.rpm
rpm -K dist/Velora-Fedora-x86_64.rpm
