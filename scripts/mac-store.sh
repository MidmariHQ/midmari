#!/bin/sh
# Builds Midmari.pkg for the Mac App Store.
# MIDMARI_BUILD is the number of the build. Without it, the time gives one.
# Usage: scripts/with-apple-keys.sh scripts/mac-store.sh
set -eu
cd "$(dirname "$0")/.."
folder=target/release/bundle/store
app=$folder/Midmari.app
bundle=$(MIDMARI_SIGN_IDENTITY='' scripts/bundle.sh | tail -1)
rm -rf "$folder"
mkdir -p "$folder"
ditto "$bundle" "$app"
info=$app/Contents/Info.plist
# The iPhone app has the same ID, so both are one app in the store.
plutil -replace CFBundleIdentifier -string com.midmari.app "$info"
# The store takes each number once, and a later one must be higher.
plutil -replace CFBundleVersion -string "${MIDMARI_BUILD:-$(date -u +%Y%m%d%H%M)}" "$info"
# The first macOS for which the store takes an app without code for Intel.
plutil -replace LSMinimumSystemVersion -string 12.0 "$info"
plutil -replace ITSAppUsesNonExemptEncryption -bool false "$info"
cp assets/PrivacyInfo.xcprivacy "$app/Contents/Resources/"
# Only you can read the profile in secrets, and the store refuses an app with such a file.
install -m 644 "$MIDMARI_MAC_PROFILE" "$app/Contents/embedded.provisionprofile"
# The store refuses a file with the mark of a download.
xattr -cr "$app"

rights=$folder/rights.plist
cp assets/store.plist "$rights"
/usr/libexec/PlistBuddy \
    -c "Add :com.apple.application-identifier string $MIDMARI_APPLE_TEAM.com.midmari.app" \
    -c "Add :com.apple.developer.team-identifier string $MIDMARI_APPLE_TEAM" "$rights"
codesign --force --options runtime --timestamp --entitlements "$rights" --sign "$MIDMARI_STORE_IDENTITY" "$app"
rm "$rights"
codesign --verify --strict "$app"
productbuild --quiet --component "$app" /Applications --sign "$MIDMARI_STORE_INSTALLER" "$folder/Midmari.pkg"
echo "$folder/Midmari.pkg"
