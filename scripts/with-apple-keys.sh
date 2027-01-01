#!/bin/sh
# Runs a command that can sign with the keys of secrets/ios, and takes them away after it.
# The keys go into a keychain of their own, so the one of the person stays as it is.
# Usage: scripts/with-apple-keys.sh make installer
set -eu
cd "$(dirname "$0")/.."
folder=$PWD/secrets/ios
place=$(mktemp -d)
keychain=$place/midmari.keychain-db
profiles="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
before=$(security list-keychains -d user | sed 's/^ *"//; s/"$//')
put_back() {
    echo "$before" | tr '\n' '\0' | xargs -0 security list-keychains -d user -s
    security delete-keychain "$keychain" 2> /dev/null || true
    [ ! -f "$place/added" ] || while read -r file; do rm -f "$file"; done < "$place/added"
    rm -rf "$place"
}
trap put_back EXIT
trap 'exit 1' HUP INT TERM

word=$(openssl rand -hex 16)
security create-keychain -p "$word" "$keychain"
security set-keychain-settings -u -t 7200 "$keychain"
security unlock-keychain -p "$word" "$keychain"
for name in apple-distribution mac-installer developer-id; do
    security import "$folder/$name.p12" -k "$keychain" -P "$(cat "$folder/p12-password.txt")" \
        -T /usr/bin/codesign -T /usr/bin/productbuild > /dev/null
done
# Without this, macOS asks the person in a window before codesign uses a key.
security set-key-partition-list -S apple-tool:,apple: -s -k "$word" "$keychain" > /dev/null
{ echo "$keychain"; echo "$before"; } | tr '\n' '\0' | xargs -0 security list-keychains -d user -s

mkdir -p "$profiles"
for file in "$folder"/*.mobileprovision; do
    security cms -D -i "$file" > "$place/profile.plist"
    copy="$profiles/$(plutil -extract UUID raw "$place/profile.plist").mobileprovision"
    if [ ! -e "$copy" ]; then
        cp "$file" "$copy"
        echo "$copy" >> "$place/added"
    fi
done

# The hash of a certificate names exactly one, also when this Mac has keys of another team.
identity() {
    security find-identity -v "$keychain" | sed -n "s/^ *[0-9]*) \([0-9A-F]*\) \"$1:.*/\1/p" | head -n 1
}
MIDMARI_APPLE_TEAM=$(plutil -extract TeamIdentifier.0 raw "$place/profile.plist")
MIDMARI_SIGN_IDENTITY=$(identity "Developer ID Application")
MIDMARI_STORE_IDENTITY=$(identity "Apple Distribution")
MIDMARI_STORE_INSTALLER=$(identity "3rd Party Mac Developer Installer")
MIDMARI_MAC_PROFILE=$folder/mac-app-store.provisionprofile
export MIDMARI_APPLE_TEAM MIDMARI_SIGN_IDENTITY MIDMARI_STORE_IDENTITY MIDMARI_STORE_INSTALLER MIDMARI_MAC_PROFILE
if [ -s "$folder/api-key.p8" ]; then
    MIDMARI_API_KEY=$folder/api-key.p8
    MIDMARI_API_KEY_ID=$(cat "$folder/api-key-id.txt")
    MIDMARI_API_ISSUER_ID=$(cat "$folder/api-issuer-id.txt")
    export MIDMARI_API_KEY MIDMARI_API_KEY_ID MIDMARI_API_ISSUER_ID
fi
"$@"
