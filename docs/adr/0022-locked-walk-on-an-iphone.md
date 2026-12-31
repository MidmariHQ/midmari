# 0022: An iPhone walks on while it is locked

## Status

accepted

## Decision

A walk on an iPhone goes on while the phone is locked or shows another app. The app uses the background mode for Bluetooth, so iOS wakes it for each word of the treadmill. When iOS did not let the app run for 10 seconds, the walk pauses and the belt stops.

## Why

A person on a belt puts the phone away, and the phone then locks. A walk that pauses there cannot be used.

iOS has no service that keeps an app alive, as Android does. But a treadmill sends its speed about twice a second while the belt moves, and each message wakes the app. An exercise session of Health is another way. It needs iOS 26 and a permission for Health data, so it stays the second choice.

These times come from an iPhone with iOS 27 and a treadmill with a FitShow module, with nobody on the belt and with the sound of the scene on:

| What happens | What was measured |
|---|---|
| A step of 120 seconds ends the session, with no press for two minutes | On time: 120.0 seconds. The stop goes out after 0.1 seconds, and a belt at 3 km/h is still after 7 seconds |
| A press on Skip on the lock screen | The new speed goes out after 0.1 seconds |
| A press on Pause on the lock screen at 4 km/h | The stop goes out after 0.1 seconds. The belt is still after 9 seconds |
| A press on Resume on the lock screen, one second after the belt is still | The start goes out after 0.1 seconds |
| The longest time without the app in a walk of three minutes | Less than 2 seconds |

## Cost

- The sound of a scene also keeps an app awake. It is not measured whether Bluetooth alone is enough, how Resume works after a long pause, or how a new speed goes out without a press.
- When iOS ends the app by force, or Bluetooth fails, the belt goes on until Midmari is connected again. Only the safety key and the stop button of the treadmill work before that.
- A treadmill can be silent while its belt is still. iOS can then stop the app, and the next walk waits for the person.
- The App Store asks for the reason for each background mode.
- The times come from one phone and one treadmill.

## Where

- `StayAlive` in `crates/adapters/src/platform/ios.rs`, and the background modes in `ios/project.yml`
- `App::catch_up` and `App::needs_the_app` in `crates/app`
- [A treadmill on an iPhone](../phones.md#a-treadmill-on-an-iphone), [Treadmill](../treadmill.md)
