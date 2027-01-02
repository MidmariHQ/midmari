# Design system

Everything that the look of Midmari is made of: the raw files, and sheets with samples. [DESIGN.md](DESIGN.md) is the short guide for people and for agents, with the values at its top. [docs/design.md](../docs/design.md) has every rule.

Open [index.html](index.html) for all sheets on one page. Hexa moves there.

| | |
|---|---|
| ![The icon](samples/brand.webp) | ![Hexa](samples/hexa.webp) |
| ![Colors](samples/colors.webp) | ![Controls](samples/controls.webp) |
| ![Words](samples/words.webp) | ![Scenes](samples/scenes.webp) |

## Files

| File | What it is | Change it here? |
|---|---|---|
| `icon/icon.svg` | The icon, for 48 pixels and up | Yes |
| `icon/icon-small.svg` | The icon for 32 pixels and below | Yes |
| `hexa/draw.mjs` | Draws every pose of Hexa from its joints | Yes |
| `hexa/*.svg` | Each pose in one file that moves by itself, for a page or a slide | No, `draw.mjs` writes them |
| `hexa/hexa-poses.mp4` | A film of every pose, and of the three characters of the website: at a laptop, with a book, and on a run | No, it is recorded |
| `icons/*.svg` | The icons of the app | No, they come from the Slint files |
| `DESIGN.md` | The guide. Its values come from `theme.slint`, in the [format of Google Labs](https://github.com/google-labs-code/design.md) | The words, not the values |
| `words.js` | The texts of the app in each language, for the mockup | No, they come from `crates/app/translations` |
| `tokens.json` | Colors, sizes of text, and times | No, they come from `theme.slint` |
| `index.html`, `samples/` | The sheets | No, `build.mjs` writes them |
| `mockup.html` | The whole app as a page, to try a change before it is built | Yes |

The website draws its characters in its own repository, in `src/sitter.js`, `src/runner.js`, and `src/hexa.js`, with the colors of `hexa/draw.mjs`. The pictures of the scenes are in `crates/app/ui/scenes`, and the fonts are in `crates/app/ui/theme`.

## After a change

```sh
node design/build.mjs pictures
```

It draws Hexa for the app too, copies the icon to `assets/icon.svg`, and takes the pictures in `samples/` with Chrome. `CHROME` names another place of the browser. Without the word `pictures`, it needs Node only.

After a change of the icon, draw the other icon files again. [docs/development.md](../docs/development.md) lists them.
