# 0034: Plum, coral, and cream

## Status

accepted

## Decision

Colors keep the roles of Material Design 3, with a palette of our own: coral for focus, cream for rest, and berry, a light plum, for the one colorful card of a screen. The dark theme stands on a night blue. The light theme stands on cream, and rest is plum there. The icon, the character, the app, and the website share these colors. Shapes are flat: one color with at most one darker or lighter part, and no shine. The controls are our own components.

## Why

A person sees the icon first, then the store page, then the app. With one palette and one character, each of them looks like the same thing. Plum is rare among timers, and warm, so the app has a look of its own.

A quiet night blue fills the large surfaces of the dark theme, because a strong color on every surface leaves nothing that stands out. It is also the color of the sky in most scenes, so a scene flows into the page.

Coral and cream also differ in brightness, so focus and rest stay apart for a person who sees few colors. The roles stay, because each color then has one job in both themes.

A flat shape is cheap to draw, and it is the same as a vector, in a small icon, and in print.

## Cost

- No tool derives the colors, so a check of the contrast of all text, on the page and on each scene, must run after each change of a color.
- The pictures of the scenes end in the color of the page. A new color of the page needs new pictures.
- Cream on the light page has no contrast, so rest has another color there.
- We build and test the controls: their focus, their keyboard use, and their names for screen readers.

## Where

- [Design](../design.md#colors)
- `ui/theme`, `ui/components`, `ui/hexa`, and `ui/scenes` in the `app` crate
- `design`, with the raw files and the samples
- `assets/icon.svg`, and the icons of the phones in `ios` and `android`
