# 0016: The app is closed source, and uses the royalty-free license of Slint

## Status

accepted

## Decision

The code and the pictures of Midmari are closed, with all rights reserved. Slint is used under its royalty-free license 2.0. A part with another license is named in `THIRD-PARTY.md`.

## Why

The owner decides who gets the code. Closed code can be opened later, but a copy that is out under an open license stays open. The other free license of Slint is the GPL, and it would give the code to every person who gets the app. The royalty-free license asks for no code.

The royalty-free license asks for one of two things: the `AboutSlint` logo in the app, or the badge of Slint on a public page. The app has the logo and the README has the badge, because the people with the app do not see the repository.

## Cost

- A person cannot check what the app does with their data, and nobody else can repair it.
- People cannot load a release from a private repository, so the files need a public place.
- The repository holds the recordings of the scenes, and their license does not allow to give out a file on its own. So the repository stays private, also its history.
- The royalty-free license does not cover embedded systems, such as a screen built into a treadmill.
- A new library, font, picture, or sound needs a look at its license, and a row in `THIRD-PARTY.md` when it is not code from crates.io.
- A library without a license text in its package needs that text in `assets/notices.txt`.

## Where

`LICENSE`, `THIRD-PARTY.md`, `deny.toml`, `scripts/licenses.sh`, the README, and [About](../design.md#settings) in the settings.
