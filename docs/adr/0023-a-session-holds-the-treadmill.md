# 0023: Only a session holds the treadmill

## Status

accepted

## Decision

The app connects when a session that uses the treadmill starts or resumes. It lets the treadmill go when the belt is still:

- at once after Stop and at the end of the session
- after 30 seconds in a pause
- at once in a pause while the app is off the screen of a phone

## Why

A treadmill takes one connection, and other devices cannot find it as long as it has one. So a paused session that someone forgets must not hold it.

Most pauses are short, such as for a drink. In 30 seconds, a person beside the belt goes on at once, with Resume or with the start button of the treadmill.

A phone can put a paused app to sleep, and then no 30 seconds end. So off the screen the app does not wait.

A belt that still moves keeps the connection, because only a connection can send another stop. A step without a speed, such as a rest, keeps it too: the session runs, and the next walk begins by itself.

## Cost

- Each start waits for the connection, for about 3 to 7 seconds, before the countdown of the treadmill. After a longer pause, Resume waits too.
- After the app let the treadmill go, its start button moves the belt, and the session stays paused until the person presses Resume.
- The settings cannot stay connected. They test a treadmill for a moment.
- Without a session, the app does not see a belt that a person starts at the treadmill.

## Where

- [Features](../features.md#treadmill)
- [Architecture](../architecture.md)
- `crates/core/src/belt/mod.rs`
- `crates/app/src/treadmill.rs`
