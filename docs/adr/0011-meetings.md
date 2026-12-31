# 0011: Meetings come from the system and from calendar links, and are not saved

## Status

accepted

## Decision

The app reads meetings from the calendar of the system on macOS and on phones, and from calendar links on every system. It reads them again every 5 minutes, and keeps them in memory only. The address of a link is in the secret store.

## Why

Most calendar services offer a link to a file in the iCalendar format (ICS), so one reader covers them without an account for each. The calendar of the system already has the calendars of a person, with one permission.

Anyone who has the address of a private calendar can read it. So the app treats the address like a password: the settings file has only the name of the link.

A saved copy of a meeting would be out of date soon, and would keep names of people and customers on the disk. When a calendar does not answer, the meetings of the last answer stay on the screen, with their time.

The `calcard` library reads the format. It also knows the names that Outlook gives to time zones. The app expands each repeating meeting on its own, together with its changed dates.

## Cost

- After a start without a network, the meetings of a link are missing until it answers.
- A change of a meeting can take 5 minutes to show.
- Linux has no calendar that every desktop shares, and Windows offers none to the app, so both have links only.

## Where

- [Features](../features.md#calendars-and-slack)
- [Decision 0012](0012-planned-routines-in-a-calendar.md), for what the app writes
- `crates/adapters/src/calendar/`
