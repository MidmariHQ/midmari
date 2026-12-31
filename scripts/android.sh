#!/bin/sh
# Builds Midmari.apk for a phone with an ARM processor of 64 bits. With `run`, it installs and opens the app on the connected phone.
# Needs the SDK and the NDK of Android, a JDK 17, Gradle, cargo-ndk, and the target aarch64-linux-android of Rust.
# ANDROID_HOME, ANDROID_NDK_HOME, and JAVA_HOME name other places for them than the usual ones.
# Usage: scripts/android.sh [run]
set -e
cd "$(dirname "$0")/.."
if [ "$(uname)" = Darwin ]; then
    : "${ANDROID_HOME:=$HOME/Library/Android/sdk}" "${JAVA_HOME:=$(/usr/libexec/java_home -v 17)}"
fi
: "${ANDROID_HOME:=$HOME/Android/Sdk}"
: "${ANDROID_NDK_HOME:=$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -n 1)}"
# Slint compiles its part in Java against this file. Without it, Slint looks for the oldest system, which need not be here.
ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
# The Skia that Slint brings is built with NDK 30. With an older one, the app builds, and then Android cannot load it.
ndk=$(sed -n 's/^Pkg.Revision *= *\([0-9]*\).*/\1/p' "$ANDROID_NDK_HOME/source.properties")
if [ "$ndk" -lt 30 ]; then
    echo "The app needs NDK 30 or newer, and $ANDROID_NDK_HOME is $ndk. Install it: sdkmanager 'ndk;30.0.16248370'" >&2
    exit 1
fi
export ANDROID_HOME ANDROID_NDK_HOME ANDROID_JAR JAVA_HOME

# Only Android needs a library that another program can load, so the app does not ask for one in Cargo.toml.
cargo ndk --target arm64-v8a --platform 26 --output-dir target/android/libs \
    rustc --locked --release --package midmari --lib --crate-type cdylib
btleplug=$(cargo metadata --locked --format-version 1 --filter-platform aarch64-linux-android |
    sed -n 's|.*"manifest_path":"\([^"]*/btleplug-[^"/]*\)/Cargo.toml".*|\1|p')
gradle --quiet -Pbtleplug="$btleplug" --project-dir android --project-cache-dir ../target/android/gradle assembleDebug
apk=target/android/Midmari.apk
cp target/android/app/outputs/apk/debug/app-debug.apk "$apk"
echo "$apk"

if [ "$1" = run ]; then
    adb install -r "$apk"
    adb shell am start -n com.midmari.app/android.app.NativeActivity
fi
