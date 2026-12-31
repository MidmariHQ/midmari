#!/bin/sh
# Builds Midmari.app for macOS.
# Needs cargo-bundle and cargo-about: make setup
# Usage: scripts/bundle.sh
# MIDMARI_SIGN_IDENTITY names the certificate for other computers. See docs/release.md.
set -e
cd "$(dirname "$0")/.."
scripts/licenses.sh
(cd crates/app && cargo bundle --release --format osx)
app=target/release/bundle/osx/Midmari.app
# The questions of macOS in each language.
cp -R assets/permissions/*.lproj "$app/Contents/Resources/"
# macOS ties permissions, such as notifications, to a signed bundle.
if [ -n "$MIDMARI_SIGN_IDENTITY" ]; then
    codesign --force --options runtime --timestamp --entitlements assets/entitlements.plist \
        --sign "$MIDMARI_SIGN_IDENTITY" "$app"
else
    # A signature for this computer only.
    codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"
echo "$app"
