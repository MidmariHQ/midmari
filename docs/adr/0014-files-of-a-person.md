# 0014: The app keeps its own copy of the files that a person adds

## Status

accepted

## Decision

A picture for a scene and a sound are copied into the data folder, under a new random name. The database holds that name, and not the place of the first file. A routine holds only the ID of a scene and of a sound.

## Why

A person moves, renames, and deletes files, and opens pictures from a stick or a phone. A path in the database would then point at nothing. A copy also needs no lasting permission from the system to read other folders.

A file is outside the database, because a photo is large, and each save would copy it again.

A routine or an old session can name a scene that is deleted. An ID that nothing knows counts as no scene, or as the bell for an alert, so a deletion never changes a routine, and never stops the app from reading its data.

The copies that nothing uses go away when the app starts, and when a person deletes all data.

The `symphonia` library reads the sounds, through `rodio`. It is written in Rust, so every system reads the same formats, and it brings no library of the system. Its license, the MPL 2.0, asks that a changed file of it stays open. The app changes none. Only its crates may have this license, and `deny.toml` names each one.

The `rfd` library opens the window of the system that picks a file. On Linux it asks the desktop through its portal.

## Cost

- Each file takes its place on the disk twice.
- The export has the names of the files, and not the files.
- An OGG file with Opus, and an M4A file with copy protection or with ALAC, cannot be read.
- Each copy of the app for others has to say where the source of `symphonia` is.
- A Linux desktop without a portal needs Zenity for the window.

## Where

- [Features](../features.md#scenes)
- `crates/core/src/scene.rs`
- `crates/core/src/sound.rs`
- `crates/adapters/src/files.rs`
- `crates/adapters/src/audio.rs`
- `crates/app/src/sounds.rs`
- `crates/app/src/pictures.rs`
