# 0029: On macOS, the app measures how loud the other apps are

## Status

accepted

## Decision

While a scene sounds and another app holds the speakers, the app reads how loud that app is through a process tap of macOS. The scene is quiet only for a sound that a person can hear.

## Why

macOS tells which apps hold the speakers. Many players keep them during a pause and send silence. A paused video would then keep a scene quiet for hours, and nobody could tell why.

The system knows which player is the current one and whether it is paused, but an app may not ask for that. A question to each player needs code for each one, and leaves out browsers and calls.

## Cost

- macOS asks for the permission to record the sound of the system. It asks only when a scene starts to sound while another app holds the speakers.
- Without the permission, macOS gives silence. The scene then plays over other apps.
- The app keeps one number, the loudest value since the last look. It never keeps or sends the sound.
- macOS has the tap since version 14.2. The app looks for its functions while it runs, so an older macOS still opens the app.
- macOS ties the permission to the signature. A build that is signed for one computer only asks again after each new build.

## Where

- `crates/adapters/src/platform/macos_others.rs`
- `NSAudioCaptureUsageDescription` in `assets/info.plist` and `assets/permissions/`
- [Decision 0026](0026-make-way-for-other-apps.md) has the rule for all systems
