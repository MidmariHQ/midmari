# 0007: A look of our own on Material roles

## Status

superseded by 0034

## Decision

Colors keep the roles of Material Design 3, with a palette of our own: indigo surfaces, orange for focus, and cyan for rest. The navigation, the raised Start button, the tiles, the chips, and the cards are our own components.

## Why

The app must look like itself on every system, and a plain Material app looks like many others. The roles stay, because each color then has one job in both themes. The bar with a raised button, the tiles, and the chips are each a small shape with an icon and a word, so they cost little to build.

## Cost

We build and test these controls: their focus, their keyboard use, and their names for screen readers. No tool derives our colors, so a check of the contrast of all text must run after each change of a color.

## Where

[Design](../design.md#colors), and `ui/theme` and `ui/components` in the `app` crate.
