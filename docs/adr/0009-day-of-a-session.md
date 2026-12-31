# 0009: A session keeps the day on the clock where it started

## Status

accepted

## Decision

A session saves its start as seconds since 1970 in UTC, and also the day and the minute on the clock where you were. Totals, streaks, and the history use that day. A session that runs over midnight belongs to the day on which it started.

## Why

A streak is about your days. When you travel, a time zone worked out later would move old sessions to another day and end a streak that you kept. The saved day never changes.

One day for each session keeps the history and the chart in agreement: the chart of a day is the sum of the sessions listed under it. Splitting a session at midnight would make one run appear twice.

The time in UTC stays the exact moment, for an export and for the order of sessions.

## Cost

A long session late in the evening gives all its focus to one day. The history does not store the name of the time zone.

## Where

[Architecture](../architecture.md#data), `history.rs` in `core`, `clock.rs` in `app`, and the table of sessions in `adapters`.
