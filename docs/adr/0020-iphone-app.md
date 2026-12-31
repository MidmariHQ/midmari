# 0020: Xcode packs the iPhone app around one Rust library

## Status

accepted

## Decision

Cargo builds the app as a static library. A small Swift app in `ios/` links it and calls its start. XcodeGen makes the Xcode project from `ios/project.yml`, and the project is not in the repository. The app needs iOS 17.

## Why

The buttons of a Live Activity run Swift code inside the app, and its card is a Swift extension. So the app needs a Swift part, and Xcode has to build and sign it. With a library, Xcode signs the whole app in its usual way, and Android already starts the same code as a library.

A file of Xcode is long and hard to review. The file of XcodeGen is short, and says only what differs from the usual.

iOS 17 is the first one with buttons in a Live Activity.

## Cost

- A build needs a Mac with Xcode, and XcodeGen.
- `ios/project.yml` names the parts of iOS that the library links. A new library can need one more.
- A test build has the ID `com.midmari.app.test`, so the ID of the release stays free. The ID cannot change after the first release in the App Store.

## Where

- `ios/` and `scripts/ios.sh`
- `midmari_main` in `crates/app/src/lib.rs`, and `crates/adapters/src/platform/ios.rs`
- [Phones](../phones.md#iphone)
