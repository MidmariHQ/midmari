---
version: "alpha"
name: "Midmari"
description: "An animated interval timer and day planner: night blue, coral, and cream, around one ring."
colors:
  primary: "#ff8791"
  dark:
    focus: "#ff8791"
    rest: "#fff3d5"
    prepare: "#d9a7e0"
    focus-word: "#ffb3b8"
    rest-word: "#fff3d5"
    page: "#2a2940"
    ink: "#fff6e6"
    soft: "#d3cbdc"
    line: "#4c4a69"
    fill: "#ffffff14"
    on-focus: "#43102a"
    light-dot: "#ffffff"
    card: "#454462"
    card-foot: "#353450"
    edge: "#ffffff14"
    shadow: "#0000002b"
    rail: "#211f33"
    raised: "#403f5c"
    low: "#32314b"
    problem: "#ffb0a0"
    veil: "#1e1d30"
    shade: "#0d0b1a99"
    berry: "#802953bf"
    berry-foot: "#20103040"
    berry-focus: "#ff8791"
    berry-rest: "#fff3d5"
    berry-prepare: "#f0c9f4"
    on-white: "#35152c"
    training: "#ffb07a"
    work: "#c9b0ff"
    study: "#8fd6b0"
  light:
    focus: "#c92a4c"
    rest: "#552046"
    prepare: "#8a4a94"
    focus-word: "#a81f3e"
    rest-word: "#552046"
    page: "#fff8f3"
    ink: "#35152c"
    soft: "#6b4560"
    line: "#ecd2d0"
    fill: "#5520460f"
    on-focus: "#ffffff"
    light-dot: "#35152c"
    card: "#ffffff"
    edge: "#35152c0d"
    shadow: "#35152c14"
    rail: "#f5e2de"
    raised: "#ffffff"
    low: "#ffffff"
    problem: "#b3142f"
    veil: "#fff8f3"
    shade: "#0d0b1a99"
    berry: "#802953"
    berry-foot: "#20103040"
    berry-focus: "#ff8791"
    berry-rest: "#fff3d5"
    berry-prepare: "#f0c9f4"
    on-white: "#35152c"
    training: "#a04a12"
    work: "#6a45b8"
    study: "#1b7043"
typography:
  countdown:
    fontFamily: "Ubuntu Sans"
    fontSize: "44px"
    fontWeight: 700
    lineHeight: 1.1
    fontFeature: "tnum"
  headline:
    fontFamily: "Ubuntu Sans"
    fontSize: "24px"
    fontWeight: 600
    lineHeight: 1.2
  title:
    fontFamily: "Ubuntu Sans"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.3
  part:
    fontFamily: "Ubuntu Sans"
    fontSize: "18px"
    fontWeight: 600
    lineHeight: 1.3
  button:
    fontFamily: "Ubuntu Sans"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.3
  row:
    fontFamily: "Ubuntu Sans"
    fontSize: "15px"
    fontWeight: 500
    lineHeight: 1.35
  body:
    fontFamily: "Ubuntu Sans"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.4
  note:
    fontFamily: "Ubuntu Sans"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.35
  tiny:
    fontFamily: "Ubuntu Sans"
    fontSize: "11px"
    fontWeight: 400
    lineHeight: 1.3
rounded:
  field: "14px"
  tile: "18px"
  card: "22px"
  pill: "9999px"
spacing:
  unit: "2px"
  small: "8px"
  medium: "12px"
  large: "20px"
  touch: "44px"
motion:
  panel-enter:
    duration: "280ms"
    timingFunction: "ease-out"
  button-rise:
    duration: "280ms"
    timingFunction: "ease-in-out"
  step-change:
    duration: "800ms"
    timingFunction: "ease-in-out"
  scene-change:
    duration: "1600ms"
    timingFunction: "ease-in-out"
  ring-draw:
    duration: "1300ms"
    timingFunction: "cubic-bezier(0.33, 1, 0.68, 1)"
  session-end:
    duration: "1500ms"
    timingFunction: "cubic-bezier(0.33, 1, 0.68, 1)"
components:
  button-first:
    backgroundColor: "{colors.dark.focus}"
    textColor: "{colors.dark.on-focus}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    height: "52px"
    padding: "0 30px"
  button-first-light:
    backgroundColor: "{colors.light.focus}"
    textColor: "{colors.light.on-focus}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    height: "52px"
    padding: "0 30px"
  button-start:
    backgroundColor: "{colors.dark.focus}"
    textColor: "{colors.dark.on-focus}"
    size: "72px"
  button-start-light:
    backgroundColor: "{colors.light.focus}"
    textColor: "{colors.light.on-focus}"
    size: "72px"
  button-soft:
    backgroundColor: "{colors.dark.card}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    height: "{spacing.touch}"
    padding: "0 20px"
  button-soft-light:
    backgroundColor: "{colors.light.card}"
    textColor: "{colors.light.ink}"
    typography: "{typography.button}"
    rounded: "{rounded.pill}"
    height: "{spacing.touch}"
    padding: "0 20px"
  tile:
    backgroundColor: "{colors.dark.card}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.tile}"
    height: "66px"
  tile-light:
    backgroundColor: "{colors.light.card}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.tile}"
    height: "66px"
  card:
    backgroundColor: "{colors.dark.low}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.row}"
    rounded: "{rounded.card}"
    padding: "{spacing.large}"
  card-light:
    backgroundColor: "{colors.light.low}"
    textColor: "{colors.light.ink}"
    typography: "{typography.row}"
    rounded: "{rounded.card}"
    padding: "{spacing.large}"
  field:
    backgroundColor: "{colors.dark.raised}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.row}"
    rounded: "{rounded.field}"
    height: "{spacing.touch}"
  field-light:
    backgroundColor: "{colors.light.raised}"
    textColor: "{colors.light.ink}"
    typography: "{typography.row}"
    rounded: "{rounded.field}"
    height: "{spacing.touch}"
  page:
    backgroundColor: "{colors.dark.page}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body}"
  page-light:
    backgroundColor: "{colors.light.page}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body}"
  hero:
    backgroundColor: "{colors.light.berry}"
    textColor: "#ffffff"
    typography: "{typography.part}"
    rounded: "{rounded.card}"
    padding: "{spacing.large}"
---

# Midmari

## Overview

Midmari times focus, rest, and training. It looks calm during focus and lively at the moments that matter. A person often sees it from across a room, or while walking, so the time is the largest thing on the screen.

One ring carries the whole design. Hexa, the character, stands in it and does what the person does. Everything else is quiet.

The values above are written from `crates/app/ui/theme/theme.slint` by `node design/build.mjs`. Change them there. [docs/design.md](../docs/design.md) has every rule, and [index.html](index.html) shows the samples.

## Colors

Each color has a job, and each theme has its own value for it. Use the group `dark` or the group `light`, and never mix them on one surface.

- **Focus** is coral. It marks focus, and the first button of a screen. It is also `primary`.
- **Rest** is cream on the dark theme and plum on the light one. It marks rest and walking.
- **Prepare** is lilac. It marks the time to get ready.
- **Focus-word** and **rest-word** are the same roles for words, readable on the page.
- **Rail, page, low, card, raised** are the surfaces, from the lowest to the highest. Night blue on the dark theme, warm white on the light one. A card runs from `card` to `card-foot`.
- **Berry** is for the one colorful card of a screen, with the curve `berry-foot` at its foot. Its words are white. On the dark theme the page shows through it a little.
- **Training, work, study** tint the icon of a category, the circle behind it, and the bar of its total.
- **Problem** is for what went wrong, and for delete.

## Typography

Ubuntu Sans, with digits of one width, so the words beside a number stand still while it changes. Arabic has Noto Kufi Arabic for titles and Noto Naskh Arabic for text. Hindi has Noto Sans Devanagari, and Chinese has Noto Sans SC. The countdown grows with the ring: 44 pixels is its size in a small window.

Weight shows order, and capitals never do. A title has one weight and one color.

## Layout

Spacing goes in steps of 2 pixels. A control is at least 44 pixels high and wide to touch.

A narrow window has one column. From 700 pixels, a screen has a list beside its details. In a short window, the ring has the left half and the controls have the right half. The bar floats at the bottom of every screen, and lists scroll behind it.

## Elevation & Depth

A card stands a little above the page: a faint light on its upper edge (`edge`) and one soft shadow (`shadow`). A list that opens over the page has the surface `raised`. Nothing else has a shadow. The ring has a soft glow in the color of the step.

## Shapes

The hexagon is the sign of the app. It is the start button, the head of Hexa, and the icon, and no other control has this shape. Other buttons have round ends. Fields, tiles, and cards have the corners above, and a larger surface has a larger corner.

## Motion

Movement shows what changed. A panel slides from its side, a step fades into the next one, and the ring draws itself when a session starts. Hexa moves as its pose needs: the hands type, a page turns, a dumbbell goes up. It never bobs, and its feet stay still when the legs have nothing to do.

With reduced motion, every time above is 0 and Hexa stands still. Nothing moves while the window is hidden.

## Voice & Content Strategy

Plain words and short sentences. A button says what it does: "Plan my day", "Start", "Export". A problem says what happened and what to do next, and it never says sorry. The word for a thing is the same on every screen.

## Components

- **Button-first**: one on a screen, for its main action. An action that starts something has a play sign and a word.
- **Button-start**: the hexagon in the middle of the bar. It only starts and pauses.
- **Button-soft** and **tile**: every other action. Back, Skip, 1 minute, and Stop are four equal tiles.
- **Card**: one topic each.
- **Hero**: the berry card, for the most important thing of a screen. Its first choice is a white button.
- **Field**: a text field and a drop-down list have the same box.
- **Hexa**: nine poses in `design/hexa`. It stands in the ring over the time, in Welcome, and where a list is empty.

## Do's and Don'ts

- Do keep coral for focus and the first action.
- Do use one berry card on a screen at most.
- Do look at a change in both themes, in a narrow, a wide, and a short window, and in Arabic.
- Don't put a color into a component. Take it from the theme.
- Don't put berry or coral on the page, the cards, or the bar.
- Don't use an icon alone, unless everyone knows it and its place says what it acts on.
- Don't put Hexa in a warning.
