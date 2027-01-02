#!/bin/sh
# Builds Midmari.app for an iPhone. With `run`, it installs and opens the app on the connected one.
# With `store`, it builds Midmari.ipa for the App Store, and needs scripts/with-apple-keys.sh before it.
# MIDMARI_BUILD is the number of that build. Without it, the time gives one.
# Needs Xcode, XcodeGen, and the target aarch64-apple-ios of Rust.
# MIDMARI_APPLE_TEAM names the team that signs. Without it, the team of the development certificate signs.
# MIDMARI_APP_ID gives the app another ID than the one for tests.
# Usage: scripts/ios.sh [run|store]
set -e
cd "$(dirname "$0")/.."
[ "$1" != store ] || MIDMARI_APP_ID=com.midmari.app
: "${MIDMARI_APP_ID:=com.midmari.app.test}"
if [ -z "$MIDMARI_APPLE_TEAM" ]; then
    # An old certificate stays in the keychain, so only one that can still sign counts.
    teams=$(security find-identity -v -p codesigning | sed -n 's/^.*) \([0-9A-F]*\) "Apple Development.*/\1/p' |
        while read -r valid; do
            security find-certificate -a -Z -p -c "Apple Development" |
                sed -n "/^SHA-1 hash: $valid/,/END CERTIFICATE/p" |
                openssl x509 -noout -subject -nameopt sep_multiline | sed -n 's/^ *OU=//p'
        done | sort -u)
    if [ "$(echo "$teams" | wc -w)" -ne 1 ]; then
        echo "Not exactly one team can sign on this Mac. Name yours in MIDMARI_APPLE_TEAM." >&2
        exit 1
    fi
    MIDMARI_APPLE_TEAM=$teams
fi
export MIDMARI_APP_ID
# The same oldest system as in ios/project.yml, for the C code of the libraries.
export IPHONEOS_DEPLOYMENT_TARGET=17.0
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

# Only a phone needs a library, so the app does not ask for one in Cargo.toml.
cargo rustc --locked --release --target aarch64-apple-ios --package midmari --lib --crate-type staticlib
mkdir -p target/ios
xcodegen generate --quiet --spec ios/project.yml --project target/ios --project-root ios

if [ "$1" = store ]; then
    archive=target/ios/Midmari.xcarchive
    options=target/ios/export.plist
    # The store takes each number once, and a later one must be higher.
    xcodebuild -quiet -project target/ios/Midmari.xcodeproj -scheme Midmari -configuration Release \
        -destination generic/platform=iOS -derivedDataPath target/ios/build -archivePath "$archive" \
        CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY="$MIDMARI_STORE_IDENTITY" \
        MIDMARI_PROFILE="Midmari App Store" MIDMARI_LASTING_PROFILE="Midmari Lasting App Store" \
        DEVELOPMENT_TEAM="$MIDMARI_APPLE_TEAM" MARKETING_VERSION="$version" \
        CURRENT_PROJECT_VERSION="${MIDMARI_BUILD:-$(date -u +%Y%m%d%H%M)}" archive
    plutil -create xml1 "$options"
    plutil -insert method -string app-store-connect "$options"
    plutil -insert signingStyle -string manual "$options"
    plutil -insert signingCertificate -string "$MIDMARI_STORE_IDENTITY" "$options"
    plutil -insert teamID -string "$MIDMARI_APPLE_TEAM" "$options"
    plutil -insert manageAppVersionAndBuildNumber -bool false "$options"
    /usr/libexec/PlistBuddy -c "Add :provisioningProfiles dict" \
        -c "Add :provisioningProfiles:com.midmari.app string Midmari App Store" \
        -c "Add :provisioningProfiles:com.midmari.app.lasting string Midmari Lasting App Store" "$options"
    xcodebuild -quiet -exportArchive -archivePath "$archive" -exportOptionsPlist "$options" -exportPath target/ios/store
    echo target/ios/store/Midmari.ipa
    exit
fi

to=generic/platform=iOS
if [ "$1" = run ]; then
    list=$(mktemp)
    trap 'rm "$list"' EXIT
    xcrun devicectl list devices --quiet --json-output "$list"
    phone=$(plutil -extract result.devices raw "$list" | {
        read -r count
        i=0
        while [ "$i" -lt "$count" ]; do
            place="result.devices.$i"
            if [ "$(plutil -extract "$place.connectionProperties.tunnelState" raw "$list")" != unavailable ] &&
                [ "$(plutil -extract "$place.hardwareProperties.platform" raw "$list")" = iOS ]; then
                plutil -extract "$place.hardwareProperties.udid" raw "$list"
                break
            fi
            i=$((i + 1))
        done
    })
    [ -n "$phone" ] || { echo "No iPhone is connected" >&2; exit 1; }
    to="id=$phone"
fi
# Xcode asks Apple for a profile when there is none for this ID, and adds a new phone to the team.
xcodebuild -quiet -project target/ios/Midmari.xcodeproj -scheme Midmari -configuration Release \
    -destination "$to" -derivedDataPath target/ios/build \
    -allowProvisioningUpdates -allowProvisioningDeviceRegistration \
    DEVELOPMENT_TEAM="$MIDMARI_APPLE_TEAM" MARKETING_VERSION="$version" build
app=target/ios/build/Build/Products/Release-iphoneos/Midmari.app
echo "$app"

if [ "$1" = run ]; then
    xcrun devicectl device install app --quiet --device "$phone" "$app"
    xcrun devicectl device process launch --quiet --terminate-existing --device "$phone" "$MIDMARI_APP_ID"
fi
