# 0001: Three crates, with the rules in the center

## Status

accepted

## Decision

The app has three crates: `core` for the rules, `adapters` for contact with the outside, and `app` for the UI and the wiring. `core` depends on neither of the others.

## Why

The app runs on five systems. Rules that know nothing about a system are the same on each. Separate crates let Cargo enforce this. Modules in one crate would rely on review alone. More crates would add work and protect nothing more.

## Cost

A feature often touches all three crates. Data is converted between the rules and the UI.

## Where

[Architecture](../architecture.md#modules), and every crate under `crates/`.
