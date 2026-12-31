# 0018: Gradle packs the Android app around one Rust library

## Status

accepted

## Decision

`cargo-ndk` builds the app as a library, and a small Gradle project in `android/` packs it. The app is `com.midmari.app`, for Android 8 and newer, on phones with an ARM processor of 64 bits. Slint draws in a `NativeActivity`. The start is in the crate `app`, so there are three crates on every system.

## Why

Tools that pack a Rust app without Gradle cannot add Java or Kotlin. Midmari needs both: `btleplug` and the check of certificates bring their own, and only a service of Android can hold a session while the app is off the screen. Google Play also takes a bundle that Gradle makes.

Android 8 is the oldest version that Slint runs on. A library is needed on Android only, so the script asks Cargo for it, and a build for a computer makes none.

## Cost

- A build needs the SDK and the NDK of Android, a JDK, and Gradle, beside Rust.
- The Skia of Slint sets the oldest NDK. It is built with NDK 30, and a new version of Slint can need a newer one.
- The ID of the app cannot change after the first release on Google Play.
- Phones with other processors, and the usual emulator on an Intel computer, cannot run it.

## Where

- `android/` and `scripts/android.sh`
- `android_main` in `crates/app/src/lib.rs`, and `crates/adapters/src/platform/android/`
- [Phones](../phones.md#android)
