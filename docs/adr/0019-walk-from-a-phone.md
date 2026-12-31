# 0019: An Android phone may move a belt, also with a dark screen

## Status

accepted

## Decision

Midmari on Android connects to a treadmill and moves its belt, as on a computer. A walk goes on while the phone is locked or shows another app. A foreground service and a wake lock keep the app alive for it. When Android refuses the service, the session pauses and the belt stops.

## Why

A person on a belt puts the phone away, and the phone then locks. A walk that pauses there cannot be used.

The risk is an app that Android stops while the belt moves. These times come from a Samsung phone with Android 17 and a treadmill with a FitShow module:

| What happens | What was measured |
|---|---|
| The speed changes at a step, without a charger, locked, screen off, Android saving power | On time: 120 seconds after the first speed, for a step of 120 seconds |
| A person swipes the app away at 3 km/h | The stop goes out after 0.15 seconds. The belt is still after 7 seconds |
| A press on Pause on the lock screen at 3 km/h | The belt is still after 6 seconds |
| A press on Stop on the lock screen at 4 km/h | The stop goes out after 0.1 seconds. The belt is still after 10 seconds |
| The process ends by force at 1 km/h | The belt goes on. It is still about 12 seconds after the app opens again |

A phone that only counts down, while the person sets the speed by hand, has no such risk. But a routine with speeds is a list of what the belt should do.

## Cost

- When Android ends the process by force, or Bluetooth fails, the belt goes on until Midmari is connected again. Only the safety key and the stop button of the treadmill work before that.
- A walk keeps the processor awake, so it uses more of the battery than a session without a belt.
- Google Play asks for the reason for the service, and can refuse it.
- The times come from one phone and one treadmill. Other makers of phones end apps earlier, so each one needs a test.

## Where

- `Running` in `android/app/src/main/java`, and `running.rs` in `crates/adapters/src/platform/android/`
- `App::needs_the_app`, and `App::follow_session` in `crates/app/src/away.rs`
- [A treadmill on Android](../phones.md#a-treadmill-on-android), [Treadmill](../treadmill.md)
