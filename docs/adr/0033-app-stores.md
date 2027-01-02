# 0033: One app in the App Store, for the iPhone and the Mac

## Status

accepted

## Decision

The iPhone app and the Mac app share the ID `com.midmari.app` and one page in the App Store. The Mac app is also a download, with the ID `com.midmari.desktop`, signed with a Developer ID and checked by Apple. Scripts of this repository build, sign, and send everything. The owner releases each version in App Store Connect.

## Why

- A person who has the app on one device finds it on the other, and reads one page. App Store Connect still counts the iPhone and the Mac apart.
- The ID of an app cannot change after its first upload, and two apps cannot become one later.
- The Mac App Store takes only an app in a sandbox. The download has none, so it keeps its ID, its data, and the way Homebrew updates it.
- A person who releases by hand can test the build in TestFlight first.
- The same script gives the keys to a build on a Mac and on GitHub, so a release can go out without GitHub.

## Cost

- The Mac has two builds. The one from the store runs in a sandbox and cannot see the data of the other, so a person who changes has to export and import.
- The app from the store needs macOS 12, and the download macOS 11.
- The certificates and the profiles last one year, and the owner has to replace them.
- A build for a store runs on macOS, where a minute on GitHub costs about ten times as much as on Linux. So it starts only with a release, or by hand.

## Where

- `scripts/with-apple-keys.sh`, `scripts/mac-store.sh`, `scripts/ios.sh`, `scripts/app-store.sh`, and `scripts/store_version.py`
- `assets/store.plist` and `assets/PrivacyInfo.xcprivacy`
- `.github/workflows/stores.yml`
- [Release](../release.md) and [GitHub](../github.md)
