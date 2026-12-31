# 0008: Our own controls, and the menus and keys of the system

## Status

accepted

## Decision

The switch, the slider, the drop-down list, and the text field are our own, and look the same on every system. Inside the text field is the text input of Slint. Menus, the names of shortcuts, and the order of the buttons in a dialog follow the system.

## Why

Slint has ready controls in the style of each system, but it does not let an app choose their colors. The Cupertino switch has a contrast of 2.1 to 1 on our dark card when it is on, and 1.2 to 1 when it is off. A control needs 3 to 1 to be easy to see. The Cupertino text field is a grey box on an indigo card. The list shows a scroll bar in two styles even when every choice fits.

These controls are a few shapes each, so they are small to build. Text is the hard part: selection, copy and paste, undo, and typing in other languages. The text input of Slint does all of that, with the keys of each system.

A person works with menus and keys by habit, so those follow the system. Slint draws the menus on some systems, in a style that the build script picks: Cupertino on macOS, and Fluent on Linux and Windows. Linux gets Fluent by name, because Slint's own choice there can need Qt.

## Cost

We build and test the controls: their keyboard use, and their names and values for screen readers. Slint picks the style of the menus when the app is built, so Settings cannot offer it.

## Where

[Design](../design.md#controls), `ui/controls` and the build script in the `app` crate.
