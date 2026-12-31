# 0017: The app knows several treadmills, and connects to one

## Status

accepted

## Decision

`core` holds a list of the treadmills of a person, and one of them is the default. A session uses the one that the person chooses for it, or the default. The app is connected to one treadmill at a time.

## Why

A person can walk at home and at work, or change the treadmill. Each belt has its own lowest and highest speed, so a safe highest speed belongs to a treadmill and not to the app.

The choice belongs to the session, and not to the routine. The same routine runs at home and at work, and a routine that names a treadmill would fail in the other place.

One connection keeps the rules of the belt simple: there is only one belt that can move, and one place to send a stop. The app never changes the treadmill while the belt moves.

The list is in the settings file, and not in the database. A treadmill has an ID that is only valid on this computer, as the other settings of a device.

## Cost

- Two treadmills cannot follow one session.
- A list from another computer does not work, because the IDs differ.

## Where

- [Features](../features.md#treadmill)
- [Treadmill](../treadmill.md)
- `crates/core/src/treadmills.rs`
- `crates/adapters/src/settings.rs`
- `crates/app/src/treadmill.rs`
- `crates/app/src/chooser.rs`
