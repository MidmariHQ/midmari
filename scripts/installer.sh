#!/bin/sh
# Builds Midmari.dmg: a person drags the app into the Applications folder.
# Usage: scripts/installer.sh
# MIDMARI_NOTARY_PROFILE names the keychain entry for the check by Apple. See docs/release.md.
set -e
cd "$(dirname "$0")/.."
app=$(scripts/bundle.sh | tail -1)
image=target/release/bundle/osx/Midmari.dmg
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
ditto "$app" "$folder/Midmari.app"
cp crates/app/LICENSES.txt "$folder/Licenses.txt"
ln -s /Applications "$folder/Applications"
hdiutil create -quiet -ov -volname Midmari -srcfolder "$folder" -format UDZO "$image"
if [ -n "$MIDMARI_SIGN_IDENTITY" ]; then
    codesign --force --timestamp --sign "$MIDMARI_SIGN_IDENTITY" "$image"
fi
if [ -n "$MIDMARI_NOTARY_PROFILE" ]; then
    xcrun notarytool submit "$image" --keychain-profile "$MIDMARI_NOTARY_PROFILE" --wait
    xcrun stapler staple "$image"
fi
hdiutil verify -quiet "$image"
echo "$image"
