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
notary() {
    xcrun notarytool "$@" --key "$MIDMARI_API_KEY" --key-id "$MIDMARI_API_KEY_ID" --issuer "$MIDMARI_API_ISSUER_ID"
}
if [ -n "$MIDMARI_API_KEY" ]; then
    # Apple answers in a few minutes. Without a limit, a Mac on GitHub waits and costs money until its job ends.
    # Without an answer in this time, notarytool writes its message to the error output.
    answer=$(notary submit "$image" --wait --timeout 15m --output-format json 2>&1 | grep '^{' | tail -1) || true
    field() { echo "$answer" | plutil -extract "$1" raw - 2> /dev/null || true; }
    if [ "$(field status)" = Accepted ]; then
        xcrun stapler staple "$image"
    else
        reason=$(notary log "$(field id)" 2>&1) || true
        echo "Apple did not accept the app: $answer $reason" >&2
        # Code 7000 is about the account and not about the app. An app with a real problem goes to nobody.
        if [ -n "$(field status)" ] && ! echo "$reason" | grep -q '"statusCode": *7000'; then
            exit 1
        fi
        # The file works without the check, but macOS stops its first start. See the help page of the website.
        echo "${GITHUB_ACTIONS:+::warning::}The app has a signature, and no check by Apple." >&2
    fi
fi
hdiutil verify -quiet "$image"
echo "$image"
