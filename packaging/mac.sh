#!/bin/sh
set -eu
app=dist/Velora.app/Contents
mkdir -p "$app/MacOS"
cp target/release/velora "$app/MacOS/velora"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>velora</string>
<key>CFBundleIdentifier</key><string>org.velora.editor</string>
<key>CFBundleName</key><string>Velora</string>
<key>CFBundleVersion</key><string>0.3.0</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
mkdir -p "$app/Resources"
cp LICENSE THIRD-PARTY.txt "$app/Resources/"
codesign --force --sign - dist/Velora.app
ditto -c -k --keepParent dist/Velora.app dist/Velora-macOS.zip
codesign --verify --deep --strict dist/Velora.app
mkdir -p dist/image
ditto dist/Velora.app dist/image/Velora.app
ln -s /Applications dist/image/Applications
hdiutil create -volname Velora -srcfolder dist/image -format UDZO dist/Velora-macOS-Apple-Silicon.dmg
hdiutil verify dist/Velora-macOS-Apple-Silicon.dmg
