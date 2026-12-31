# 0012: The app marks the events that it writes to a calendar

## Status

accepted

## Decision

The app can write the planned routines of today to one calendar of the system. It is off until a person chooses the calendar. Each event has a mark in its notes: a random ID of this copy of the app, and the ID of the planned routine. The app compares the calendar with its whole plan, and changes or removes only events with its own mark.

## Why

The app reads the same calendar that it writes to. Without a mark, a planned routine would come back as a meeting and run into itself. The notes are in every form of a calendar, also in a calendar link, so both readers know the mark.

A saved list of event IDs would not help a calendar link, and a crash between the event and the list would leave an event that nobody removes. A comparison with the whole plan repairs such an event at the next change.

Two computers can write to the same calendar. Each has its own ID, so none removes the events of the other. The events of the other computer count as meetings, because the person is busy then.

An event has the name of the routine, and not the name of the task, because other people can read the calendar.

## Cost

- The calendar holds only today, also for a planned routine that repeats.
- The app sets back a change that a person makes to such an event in the calendar.
- A person who deletes the mark from the notes gets a normal meeting.
- Linux and Windows give the app no calendar of the system, so it writes nothing there.

## Where

- [Features](../features.md#calendars-and-slack)
- [Decision 0011](0011-meetings.md), for how the app reads meetings
- `ours.rs` in `crates/adapters/src/calendar/`
