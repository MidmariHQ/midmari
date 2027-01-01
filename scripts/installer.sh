#!/bin/sh
# Builds Midmari.dmg: a person drags the app into the Applications folder.
# Usage: scripts/installer.sh
# With scripts/with-apple-keys.sh before it, the file is signed and checked by Apple. See docs/release.md.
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
if [ -n "$MIDMARI_API_KEY" ]; then
    # A refusal of Apple ends with 0 too, and then the file gets no answer to add, so stapler stops the script.
    xcrun notarytool submit "$image" --key "$MIDMARI_API_KEY" --key-id "$MIDMARI_API_KEY_ID" \
        --issuer "$MIDMARI_API_ISSUER_ID" --wait
    xcrun stapler staple "$image"
fi
hdiutil verify -quiet "$image"
echo "$image"
