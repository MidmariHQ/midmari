# 0003: SQLite for records

## Status

accepted

## Decision

Routines, tasks, planned routines, and sessions are in one SQLite database on the user's computer. Settings are in a TOML file.

## Why

Stats need totals by day, week, and category, and SQL does this well. SQLite survives a crash in the middle of a write, needs no server, and works on every system of the app. Plain files would need our own code for queries and safe writes.

## Cost

Every change of the tables needs a migration. Sync between devices needs its own design.

## Where

[Architecture](../architecture.md#data), and storage in `adapters`.
