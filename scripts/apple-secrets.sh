#!/bin/sh
# Carries the keys for Apple between the folder secrets/ios and the secrets of the repository on GitHub.
# Usage: scripts/apple-secrets.sh send      from the folder to GitHub
#        scripts/apple-secrets.sh unpack    from the environment of a workflow to the folder
#        scripts/apple-secrets.sh unpack APP_STORE_CONNECT    only the secrets whose names start so
# It never shows a value.
set -eu
cd "$(dirname "$0")/.."
folder=secrets/ios
list="APPLE_DISTRIBUTION apple-distribution.p12
APPLE_MAC_INSTALLER mac-installer.p12
APPLE_DEVELOPER_ID developer-id.p12
APPLE_P12_PASSWORD p12-password.txt
APPLE_PROFILE_IPHONE app-store.mobileprovision
APPLE_PROFILE_LASTING app-store-lasting.mobileprovision
APPLE_PROFILE_MAC mac-app-store.provisionprofile
APP_STORE_CONNECT_KEY api-key.p8
APP_STORE_CONNECT_KEY_ID api-key-id.txt
APP_STORE_CONNECT_ISSUER_ID api-issuer-id.txt"

missing=
case "${1:-}" in
    send)
        for file in $(echo "$list" | cut -d ' ' -f 2); do
            [ -s "$folder/$file" ] || missing="$missing $file"
        done
        [ -z "$missing" ] || { echo "Missing in $folder:$missing" >&2; exit 1; }
        echo "$list" | while read -r name file; do
            base64 < "$folder/$file" | tr -d '\n' | gh secret set "$name" --repo MidmariHQ/midmari
        done
        ;;
    unpack)
        list=$(echo "$list" | grep "^${2:-}")
        for name in $(echo "$list" | cut -d ' ' -f 1); do
            [ -n "$(printenv "$name")" ] || missing="$missing $name"
        done
        [ -z "$missing" ] || { echo "::error::Set the secrets of the repository:$missing" >&2; exit 1; }
        umask 077
        mkdir -p "$folder"
        echo "$list" | while read -r name file; do
            printenv "$name" | base64 --decode > "$folder/$file"
        done
        ;;
    *)
        sed -n 's/^# //p' "$0" >&2
        exit 2
        ;;
esac
