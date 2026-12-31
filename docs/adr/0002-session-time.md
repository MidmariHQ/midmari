# 0002: A session counts awake time and pauses during sleep

## Status

accepted

## Decision

A session counts with `Instant`, and compares it with the wall clock to notice sleep. When the computer sleeps, the session pauses at that moment. On wake, the app offers to resume.

## Why

Time asleep is not focus, training, or study, so history must not count it. `Instant` stops during sleep on macOS and Linux, and does not jump when the user changes the clock. Counting ticks drifts. Counting with the wall clock alone would finish steps while nobody is there.

## Cost

A large manual change of the clock looks like sleep, and pauses the session. A system where `Instant` runs during sleep needs its own check. Alerts planned with the system must be removed when a session pauses.

## Where

[Architecture](../architecture.md#time), the session in `core`, and the controller in `app`.
