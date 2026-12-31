# 0026: The sound of a scene makes way for other apps

## Status

accepted

## Decision

While a scene sounds, the app asks the system once a second whether another app plays. If one does, the sound of the scene is quiet, and it comes back when the other app is silent. The app never asks for the speakers for itself.

## Why

Music, a film, or a call matters more than rain in the background. A person should not have to mute the scene for it, and to remember to switch it on again.

Android has a request for the speakers, and so do the sessions of iOS. Such a request also stops the music of the other app. A person who starts a session with music on wants to keep the music. After another app takes the speakers for good, Android also never tells when they are free again.

A question once a second works the same way on every system. The rule about when to be quiet is then one small part of `core`, which a test can check.

The session, its alerts, and the belt go on. They are the reason why the app runs.

## Cost

- The scene plays for one to two seconds under another app before it fades out, and comes back about three seconds after it.
- macOS tells what plays since version 14.2. Before that, the switch is off and says why.
- macOS tells which apps hold the speakers, also in silence, so the app measures them. [Decision 0029](0029-measure-other-apps-on-macos.md) says how.
- Windows has a meter for each app, so a paused player does not count there either.
- Linux tells about players and browsers, and not about calls.
- iOS does not count an app that plays beside others.
- On an iPhone, the scene goes on in silence, because iOS stops an app without a sound.

## Where

- [Features](../features.md#alerts), [Phones](../phones.md)
- `MakesWay` in `crates/core/src/sound.rs`
- `crates/adapters/src/audio.rs`, and `Others` in `crates/adapters/src/platform/`
