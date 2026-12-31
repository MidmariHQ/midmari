# 0005: Slint for the UI

## Status

accepted

## Decision

The UI is written in Slint, version 1.19.1 or later.

## Why

Slint draws the same UI on macOS, Linux, Windows, and phones from one Rust code base. It has animation, gradients, and a tray icon. It redraws from bindings, so the UI shows values and needs no code to keep them in step. A web view would use more memory for an app that runs all day.

## Cost

Slint is offered under the GPL, a royalty-free license, or a paid license, and the choice limits how the app can be released. It has fewer ready components than the web, so the app draws its own ring, timeline, and charts.

## Where

[Design](../design.md), and the `app` crate.
