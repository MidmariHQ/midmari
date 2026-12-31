# 0027: An import adds what is missing

## Status

accepted

## Decision

An import adds each row of the file whose ID the device does not have. A row that is there already stays as it is. The file names the pictures and the sounds of a person, and does not hold them.

## Why

A person imports a file to move to another device, or to bring two devices together. Both work when the app only adds. Every record has a unique ID, so the same file can come twice, and nothing appears two times.

The newest change could win in place of the row on the device. But the clocks of two devices differ, and a person would lose a change without a question. An import that only adds never destroys anything, so it needs no question and no Undo.

A file from outside can hold anything. So the app reads all of it before it saves, brings each value into the limits of the app, and saves everything in one change. A file that is not right changes nothing.

The pictures and the sounds would make the file hundreds of times larger, and a format of its own. Without its file, a scene or a sound shows and plays nothing, so the import leaves it out and says so.

## Cost

- A change that a person made on one device after the first import does not reach the other one.
- A person adds their own pictures and sounds again on a new device.
- Something that a person deleted comes back when an older file is imported.
- An app that does not know a word in the file, such as a newer scene, refuses the file.

## Where

- [Features](../features.md#tasks-goals-and-stats)
- [Architecture](../architecture.md#data)
- `crates/adapters/src/import.rs` and `export.sql`
- `crates/app/src/data.rs`
