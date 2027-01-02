#!/usr/bin/env node
// Builds the sheets of the design system from the files that the app uses, so a sample never differs from the app.
//
//     node design/build.mjs            draws Hexa, and writes tokens.json, icons/, words.js, index.html, and the values of DESIGN.md
//     node design/build.mjs pictures   also takes the pictures in samples/, with Chrome

import { spawn } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import "./hexa/draw.mjs";

const HERE = new URL(".", import.meta.url).pathname;
const UI = `${HERE}../crates/app/ui/`;
const read = (path) => readFileSync(path, "utf8");

// ---- Values from the theme ----

const theme = read(`${UI}theme/theme.slint`);
const values = { dark: {}, light: {} };
for (const [, name, value] of theme.matchAll(/out property <(?:color|brush)> ([a-z-]+): ([^;]+);/g)) {
  const two = value.match(/^light \? (\S+) : (.+)$/);
  for (const [mode, found] of [["light", two ? two[1] : value], ["dark", two ? two[2] : value]]) {
    values[mode][name] = found.replace(/^@linear-gradient/, "linear-gradient");
  }
}
const categories = theme.match(/category == 0 \? \(light \? (\S+) : (\S+)\) : category == 1 \? \(light \? (\S+) : (\S+)\) : \(light \? (\S+) : (\S+)\)/);
["training", "work", "study"].forEach((name, i) => ([values.light[name], values.dark[name]] = [categories[1 + 2 * i], categories[2 + 2 * i]]));
const sizes = Object.fromEntries([...theme.matchAll(/out property <length> ([a-z-]+)-size: (\d+)px/g)].map(([, name, px]) => [name, Number(px)]));
const times = Object.fromEntries([...theme.matchAll(/out property <duration> ([a-z-]+): less-motion \? 0ms : (\d+)ms/g)].map(([, name, ms]) => [name, Number(ms)]));
writeFileSync(`${HERE}tokens.json`, `${JSON.stringify({ colors: values, "sizes of text in pixels": sizes, "times in milliseconds": times }, null, 2)}\n`);

// ---- The values at the top of DESIGN.md ----

// The words below the values are written by hand, and stay.
const guide = `${HERE}DESIGN.md`;
const plain = (mode) => Object.fromEntries(Object.entries(values[mode]).flatMap(([name, value]) => {
  const stops = value.match(/^linear-gradient\(\d+deg, (\S+), (\S+)\)$/);
  return stops ? [[name, stops[1]], [`${name}-foot`, stops[2]]] : [[name, value]];
}));
const type = (size, weight, height, family = "Ubuntu Sans") => ({ fontFamily: family, fontSize: `${sizes[size]}px`, fontWeight: weight, lineHeight: height });
const moves = (name, timingFunction) => ({ duration: `${times[name]}ms`, timingFunction });
const surface = (mode, ground, words, rest) => ({ backgroundColor: `{colors.${mode}.${ground}}`, textColor: `{colors.${mode}.${words}}`, ...rest });
const each = (name, ground, words, rest) => [[name, surface("dark", ground, words, rest)], [`${name}-light`, surface("light", ground, words, rest)]];
const tokens = {
  version: "alpha",
  name: "Midmari",
  description: "An animated interval timer and day planner: night blue, coral, and cream, around one ring.",
  colors: { primary: values.dark.focus, dark: plain("dark"), light: plain("light") },
  typography: {
    countdown: { ...type("count", 700, 1.1), fontFeature: "tnum" },
    headline: type("page-title", 600, 1.2), title: type("title", 600, 1.3), part: type("part", 600, 1.3),
    button: type("button", 600, 1.3), row: type("row", 500, 1.35), body: type("text", 400, 1.4), note: type("note", 400, 1.35), tiny: type("tiny", 400, 1.3),
  },
  rounded: { field: "14px", tile: "18px", card: "22px", pill: "9999px" },
  spacing: { unit: "2px", small: "8px", medium: "12px", large: "20px", touch: "44px" },
  motion: {
    "panel-enter": moves("slide", "ease-out"), "button-rise": moves("slide", "ease-in-out"), "step-change": moves("fade", "ease-in-out"), "scene-change": moves("scene-fade", "ease-in-out"),
    "ring-draw": moves("intro", "cubic-bezier(0.33, 1, 0.68, 1)"), "session-end": moves("burst", "cubic-bezier(0.33, 1, 0.68, 1)"),
  },
  components: Object.fromEntries([
    ...each("button-first", "focus", "on-focus", { typography: "{typography.button}", rounded: "{rounded.pill}", height: "52px", padding: "0 30px" }),
    ...each("button-start", "focus", "on-focus", { size: "72px" }),
    ...each("button-soft", "card", "ink", { typography: "{typography.button}", rounded: "{rounded.pill}", height: "{spacing.touch}", padding: "0 20px" }),
    ...each("tile", "card", "ink", { typography: "{typography.body}", rounded: "{rounded.tile}", height: "66px" }),
    ...each("card", "low", "ink", { typography: "{typography.row}", rounded: "{rounded.card}", padding: "{spacing.large}" }),
    ...each("field", "raised", "ink", { typography: "{typography.row}", rounded: "{rounded.field}", height: "{spacing.touch}" }),
    ...each("page", "page", "ink", { typography: "{typography.body}" }),
    ["hero", { backgroundColor: "{colors.light.berry}", textColor: "#ffffff", typography: "{typography.part}", rounded: "{rounded.card}", padding: "{spacing.large}" }],
  ]),
};
const yaml = (part, deep = "") => Object.entries(part).map(([name, value]) =>
  typeof value === "object" ? `${deep}${name}:\n${yaml(value, `${deep}  `)}` : `${deep}${name}: ${typeof value === "number" ? value : JSON.stringify(value)}\n`).join("");
const top = yaml(tokens);
for (const [, path] of top.matchAll(/\{([^}]+)\}/g)) if (path.split(".").reduce((at, name) => at?.[name], tokens) === undefined) throw new Error(`DESIGN.md has no ${path}`);
writeFileSync(guide, `---\n${top}---\n${read(guide).replace(/^---\n[\s\S]*?\n---\n/, "")}`);

// ---- The icons of the app ----

// Each icon stands in a file of the app, after these words. The number picks one of several after them.
const [THEME, BAR, TIMER] = ["theme/theme.slint", "components/navigation.slint", "screens/timer.slint"];
const PLACES = {
  timer: [BAR, "{ name: root.names[0]"], "my-day": [BAR, "{ name: root.names[1]"], routines: [BAR, "{ name: root.names[2]"], stats: [BAR, "{ name: root.names[3]"],
  add: [THEME, "add-icon:"], close: [THEME, "close-icon:"], play: [THEME, "play-icon:"], next: [THEME, "next-icon:", 1], previous: [THEME, "previous-icon:", 1], back: [THEME, "back-icon:", 1],
  "previous-step": [TIMER, 'label: @tr("Previous step")'], "skip-step": [TIMER, 'label: @tr("Skip step")'], stop: [TIMER, 'label: @tr("Stop")'], lock: [TIMER, "padlock:"],
  slower: [TIMER, '@tr("Slower, {}"'], faster: [TIMER, '@tr("Faster, {}"'], "dark-theme": [TIMER, '@tr("Switch to dark mode")'], "light-theme": [TIMER, '@tr("Switch to dark mode")', 1],
  today: [TIMER, '@tr("Hide today")'], settings: [TIMER, 'label: @tr("Settings")'], delete: ["screens/routines.slint", '@tr("Delete'], "another": ["screens/day.slint", '@tr("Suggest another'],
};
const icons = {};
for (const [name, [file, words, pick = 0]] of Object.entries(PLACES)) {
  const text = read(UI + file);
  const at = text.indexOf(words);
  const d = [...text.slice(at, at + 900).matchAll(/"(M[\d.]+ [^"]{9,})"/g)][pick]?.[1];
  if (at < 0 || !d) throw new Error(`No icon for ${name} after ${words} in ${file}`);
  icons[name] = { d, lines: file === BAR };
}
const signs = read(`${UI}components/marks.slint`).match(/category == 0 \? "([^"]+)"\s*: root\.category == 1 \? "([^"]+)"\s*: "([^"]+)"/);
["training", "work", "study"].forEach((name, i) => (icons[name] = { d: signs[i + 1], lines: true }));
const icon = (name, color = "currentColor") => {
  const { d, lines } = icons[name];
  const paint = lines ? `fill="none" stroke="${color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"` : `fill="${color}"`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="${d}" ${paint}/></svg>`;
};
rmSync(`${HERE}icons`, { recursive: true, force: true });
mkdirSync(`${HERE}icons`);
for (const name of Object.keys(icons)) writeFileSync(`${HERE}icons/${name}.svg`, `${icon(name)}\n`);
copyFileSync(`${HERE}icon/icon.svg`, `${HERE}../assets/icon.svg`);

// ---- The texts of the app, for the mockup ----

const SPEECH = `${HERE}../crates/app/translations/`;
const quoted = (lines) => [...lines.matchAll(/"((?:[^"\\\\]|\\\\.)*)"/g)].map(([, part]) => JSON.parse(`"${part}"`)).join("");
const words = {};
for (const language of readdirSync(SPEECH).filter((name) => /^[a-z]{2}$/.test(name))) {
  const found = (words[language] = {});
  for (const entry of read(`${SPEECH}${language}/LC_MESSAGES/midmari.po`).split(/\n\n+/).slice(1)) {
    const part = (name) => quoted(entry.match(new RegExp(`^${name} ((?:".*"\\n?)+)`, "m"))?.[1] ?? "");
    const [one, many] = [part("msgid"), part("msgid_plural")];
    const forms = [...entry.matchAll(/^msgstr\[\d\] ((?:".*"\n?)+)/gm)].map(([, lines]) => quoted(lines));
    if (many) found[one] ??= [many, ...forms];
    else if (one && part("msgstr")) found[one] ??= part("msgstr");
  }
}
writeFileSync(`${HERE}words.js`, `// Written by build.mjs from crates/app/translations.\nwindow.WORDS = ${JSON.stringify(words)};\nwindow.VERSION = "${read(`${HERE}../Cargo.toml`).match(/^version = "([^"]+)"/m)[1]}";\n`);

// ---- The page ----

const css = (mode) => Object.entries(values[mode]).map(([name, value]) => `--${name}:${value}`).join(";");
// What each color is for, in the words of docs/design.md.
const COLORS = {
  "The steps of a session": [["focus", "Coral", "focus, and the first button"], ["rest", "Cream or plum", "rest and walking"], ["prepare", "Lilac", "the time to get ready"], ["focus-word", "Coral for words", "focus, readable on the page"]],
  "Surfaces, from low to high": [["rail", "Rail", "a part that is still free"], ["page", "Night blue or warm white", "the page"], ["low", "Low", "a quiet card"], ["card", "Card", "buttons and cards"], ["raised", "Raised", "a list over the page"], ["berry", "Berry", "the one colorful card"]],
  "Words and lines": [["ink", "Ink", "words"], ["soft", "Soft", "quieter words"], ["line", "Line", "lines"], ["on-focus", "On coral", "the sign on a coral button"], ["problem", "Problem", "what went wrong, and delete"]],
  Categories: [["training", "Amber", "Training"], ["work", "Violet", "Work"], ["study", "Green", "Study"]],
};
const POSES = {
  waves: "Before a session, and where a list is empty", works: "Focus at work", studies: "Focus at study", trains: "Focus in training", walks: "A step with a speed",
  runs: "A step at 7 km/h or more", rests: "Rest", cheers: "The end of a session", puzzled: "Something cannot be read",
};
const HEX = (size) => {
  const [w, h] = [size * 0.866, size];
  const at = [[0, -h], [w, -h / 2], [w, h / 2], [0, h], [-w, h / 2], [-w, -h / 2]];
  const near = (a, b, part) => [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part].map((v) => (v + size).toFixed(1)).join(" ");
  return `${at.map((q, i) => `${i ? "L" : "M"}${near(q, at.at(i - 1), 0.24)}Q${near(q, q, 0)} ${near(q, at[(i + 1) % 6], 0.24)}`).join("")}Z`;
};
const swatch = ([name, title, job]) => `<figure class="swatch"><i style="background:var(--${name})"></i><b>${title}</b><span>${job}</span><code>{${name}}</code></figure>`;
const both = (inside) => ["dark", "light"].map((mode) => `<div class="panel ${mode}">${inside.replace(/\{([a-z-]+)\}/g, (_, name) => values[mode][name].replace(/^linear-gradient\(\d+deg, (.+), (.+)\)$/, "$1 to $2"))}</div>`).join("");

const arc = (from, to, role, dim) => {
  const on = (part) => [60 + 52 * Math.sin(part * 2 * Math.PI), 60 - 52 * Math.cos(part * 2 * Math.PI)].map((v) => v.toFixed(2)).join(" ");
  return `<path d="M${on(from)}A52 52 0 ${to - from > 0.5 ? 1 : 0} 1 ${on(to)}" stroke="var(--${role})" opacity="${dim ? 0.35 : 1}"/>`;
};
const controls = `
  <div class="ring"><svg viewBox="0 0 120 120"><g fill="none" stroke-width="3.2" stroke-linecap="round">${arc(0.02, 0.32, "focus")}${arc(0.32, 0.655, "focus", true)}${arc(0.69, 0.98, "rest", true)}</g><circle cx="107" cy="82" r="3.6" fill="var(--light-dot)"/></svg>
    <div><img src="hexa/works.svg" alt=""><strong>12:45</strong><b>Focus</b><small>Round 2 of 4&ensp; Ends 10:30</small><p><i></i><i></i><i class="off"></i><i class="off"></i></p></div></div>
  <div class="stack">
    <div class="row"><button class="hex" aria-label="Start"><svg viewBox="0 0 72 72"><path d="${HEX(36)}" fill="var(--focus)"/><path transform="translate(24 24)" d="M8 5l11 7-11 7z" fill="var(--on-focus)"/></svg></button><button class="hex" aria-label="Pause"><svg viewBox="0 0 72 72"><path d="${HEX(36)}" fill="var(--focus)"/><path transform="translate(24 24)" d="M7 5h3.5v14H7zM13.500 5H17v14h-3.500z" fill="var(--on-focus)"/></svg></button>
      <button class="wide">${icon("play")}Start</button></div>
    <div class="row">${[["previous-step", "Back"], ["skip-step", "Skip"], ["add", "1 minute"], ["stop", "Stop"]].map(([name, word]) => `<button class="tile">${icon(name)}${word}</button>`).join("")}<button class="square" aria-label="Settings">${icon("settings")}</button></div>
    <div class="row"><button class="pill">Export</button><button class="pill first">Plan my day</button><span class="switch on"></span><span class="switch"></span></div>
    <div class="row">${["training", "work", "study"].map((name) => `<span class="mark" style="--tint:var(--${name})">${icon(name)}</span>`).join("")}</div>
  </div>
  <div class="hero"><small>Today</small><strong>2 h 15 min</strong><span>of focus in 5 sessions</span><button>Start now</button></div>`;

const scenes = readdirSync(`${UI}scenes`).filter((file) => file.endsWith("-wide-dark.jpg")).map((file) => file.replace("-wide-dark.jpg", ""));
const SCENES = { autumn: "Autumn forest", beach: "Quiet beach", desert: "Desert stars", lanterns: "Lantern night", north: "Northern lights", rain: "Rainy room", ramadan: "Ramadan night", sea: "Under the sea", snow: "Snowy blossoms", train: "Night train" };

const sections = {
  brand: `<h1>Midmari</h1><p class="lead">The icon, the colors, the words, and Hexa. This page reads them from the files of the app.</p>
    <div class="two"><figure><img src="icon/icon.svg" alt="The icon"><figcaption>icon/icon.svg, for 48 pixels and up</figcaption></figure>
    <figure><img src="icon/icon-small.svg" alt="The small icon"><figcaption>icon/icon-small.svg, for 32 pixels and below: bigger eyes, a thicker ring, no floor</figcaption></figure></div>
    <h2>In each size</h2><div class="two">${["#ffffff", "#14161f"].map((ground) => `<div class="sizes" style="background:${ground};color:${ground === "#ffffff" ? "#35152c" : "#fff6e6"}">${[128, 64, 48, 32, 24, 16].map((px) => `<figure><img width="${px}" height="${px}" src="icon/icon${px > 32 ? "" : "-small"}.svg" alt=""><span>${px}</span></figure>`).join("")}</div>`).join("")}</div>`,
  colors: `<h1>Colors</h1><p class="lead">Each color has a job. The left side is the dark theme, and the right side is the light one.</p><div class="two">${both(Object.entries(COLORS).map(([title, list]) => `<h3>${title}</h3><div class="swatches">${list.map(swatch).join("")}</div>`).join(""))}</div>`,
  words: `<h1>Words</h1><p class="lead">Ubuntu Sans, with digits of one width. Arabic has Noto Kufi for titles and Noto Naskh for text, Hindi has Noto Sans Devanagari, and Chinese has Noto Sans SC.</p>
    <div class="two"><div>${Object.entries(sizes).sort((a, b) => b[1] - a[1]).map(([name, px]) => `<p class="size"><span style="font-size:${px}px;font-weight:${px > 15 ? 600 : 400}">${/number|count|total/.test(name) ? "25:00" : "Focus hard. Rest well."}</span><code>${name} ${px}</code></p>`).join("")}</div>
    <div class="languages"><p style="font:600 34px Kufi" dir="rtl" lang="ar">ركّز بجد، واسترح جيدًا</p><p style="font:400 22px Naskh" dir="rtl" lang="ar">ركّز بجد، واسترح جيدًا</p><p style="font:600 28px Deva" lang="hi">मन लगाकर काम करें, अच्छे से आराम करें</p><p style="font:600 28px Hans" lang="zh">专注投入，好好休息</p><p style="font:700 96px/1 Ubuntu;margin-top:36px">00:25</p></div></div>`,
  controls: `<h1>Controls</h1><p class="lead">Coral is for the first action of a screen. The hexagon only starts and pauses.</p>${both(`<div class="controls">${controls}</div>`)}
    <h2>Icons</h2><p class="lead">24 units wide. The bar and the categories have lines of 2, and the others are filled.</p><div class="icons">${Object.keys(icons).map((name) => `<figure><img src="icons/${name}.svg" alt=""><span>${name}</span></figure>`).join("")}</div>`,
  hexa: `<h1>Hexa</h1><p class="lead">The character of the app. Its head is the start button, and its eyes are the bars of a pause sign. Each pose does what the person does.</p>
    <div class="poses">${Object.entries(POSES).map(([name, where], i) => `<figure><div class="${i % 2 ? "light" : "dark"}"><img src="hexa/${name}.svg" alt=""></div><b>${name[0].toUpperCase() + name.slice(1)}</b><span>${where}</span></figure>`).join("")}</div>`,
  scenes: `<h1>Scenes</h1><p class="lead">A scene stands behind the ring. Each one has a dark and a light picture, for tall and for wide windows. The app moves snow, leaves, lanterns, or stars over it, and paints Rainy room whole.</p>
    <div class="scenes">${scenes.map((name) => `<figure><div><img src="../crates/app/ui/scenes/${name}-wide-dark.jpg" alt=""><img src="../crates/app/ui/scenes/${name}-wide-light.jpg" alt=""></div><b>${SCENES[name] ?? name}</b></figure>`).join("")}</div>`,
};

const face = (name, file) => `@font-face{font-family:${name};src:url("../crates/app/ui/theme/${file}.ttf");font-weight:100 900}`;
writeFileSync(`${HERE}index.html`, `<!doctype html>
<!-- Built by design/build.mjs. Change the files that it reads, and run it again. -->
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Midmari design system</title>
<style>
${[["Ubuntu", "UbuntuSans"], ["Kufi", "NotoKufiArabic"], ["Naskh", "NotoNaskhArabic"], ["Deva", "NotoSansDevanagari"], ["Hans", "NotoSansSC"]].map(([a, b]) => face(a, b)).join("\n")}
.dark{${css("dark")}}
:root,.light{${css("light")}}
*{box-sizing:border-box;margin:0}body{background:var(--page);color:var(--ink);font:400 14px/1.45 Ubuntu,system-ui,sans-serif}
section{max-width:1200px;margin:auto;padding:44px 48px}h1{font-size:32px;line-height:1.2}h2{font-size:20px;margin:34px 0 12px}h3{font-size:15px;margin:20px 0 10px}h3:first-child{margin-top:0}
.lead{color:var(--soft);font-size:15px;max-width:74ch;margin:6px 0 24px}.two{display:grid;grid-template-columns:1fr 1fr;gap:28px}figure span,figcaption,code{display:block;color:var(--soft);font-size:13px}code{font-size:12px}
#brand .two>figure>img{width:78%;display:block;margin:-20px 0 0 -40px}.sizes{display:flex;align-items:end;gap:20px;padding:24px;border-radius:22px;border:1px solid #35152c14}.sizes figure{text-align:center}.sizes span{color:inherit;opacity:.75}
.panel{background:var(--page);color:var(--ink);border:1px solid var(--line);border-radius:26px;padding:26px}
.swatches{display:grid;grid-template-columns:repeat(3,1fr);gap:16px 14px}.swatch i{display:block;height:54px;border-radius:14px;border:1px solid var(--line);margin-bottom:6px}.swatch b{font-weight:600;font-size:13px}
.size{display:flex;justify-content:space-between;align-items:baseline;gap:16px;border-bottom:1px solid var(--line);padding:5px 0}.size span{line-height:1.25;white-space:nowrap}.languages{display:grid;gap:18px;align-content:start}
.panel+.panel{margin-top:22px}.two .panel+.panel{margin-top:0}.controls{display:grid;grid-template-columns:300px 1fr 260px;gap:34px;align-items:center}
.ring{position:relative;width:300px}.ring svg{display:block}.ring div{position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center}.ring img{width:82px}.ring strong{font-size:60px;line-height:1.1}.ring b{color:var(--focus-word);font-weight:600;font-size:18px}.ring small{color:var(--soft);font-size:13px}.ring p{display:flex;gap:5px;margin-top:7px}.ring p i{width:6px;height:6px;border-radius:3px;background:var(--focus)}.ring p .off{background:var(--ink);opacity:.28}
.stack{display:grid;gap:16px}.row{display:flex;gap:12px;align-items:center;flex-wrap:wrap}button{font:inherit;color:inherit;border:0;background:none;padding:0}
.tile,.square,.pill{background:var(--card);border:1px solid var(--edge);box-shadow:0 6px 18px var(--shadow)}
.hex svg{width:72px;display:block}.wide{display:inline-flex;align-items:center;gap:8px;height:52px;border-radius:26px;padding:0 30px;background:var(--focus);color:var(--on-focus);font-weight:600;font-size:18px}.wide svg,.tile svg,.square svg{width:20px;height:20px}
.tile{width:82px;height:66px;border-radius:18px;display:grid;justify-items:center;align-content:center;gap:5px;font-weight:500}.square{width:48px;height:48px;border-radius:16px;display:grid;place-items:center}
.pill{height:44px;border-radius:22px;padding:0 20px;font-size:16px;font-weight:500}.pill.first{background:var(--focus);color:var(--on-focus);font-weight:600}.switch{width:52px;height:32px;border-radius:16px;background:var(--rail);position:relative}.switch:after{content:"";position:absolute;top:5px;left:5px;width:22px;height:22px;border-radius:11px;background:var(--soft)}.switch.on{background:var(--focus)}.switch.on:after{left:25px;background:var(--on-focus)}
.mark{width:40px;height:40px;border-radius:20px;display:grid;place-items:center;color:var(--tint);background:color-mix(in srgb,var(--tint) 18%,transparent)}.mark svg{width:24px}
.hero{border-radius:24px;padding:24px;color:#fff;display:grid;gap:4px;justify-items:start;background:radial-gradient(130% 70% at 45% 118%,var(--berry-foot) 99%,transparent) var(--berry)}.hero strong{font-size:38px;line-height:1.15}.hero button{margin-top:14px;height:44px;padding:0 20px;border-radius:22px;background:#fff;color:var(--on-white);font-weight:600;font-size:16px}
.icons{display:grid;grid-template-columns:repeat(auto-fill,minmax(112px,1fr));gap:12px}.icons figure{display:grid;justify-items:center;gap:8px;padding:16px 6px;border-radius:16px;background:#fff;text-align:center}.icons img{width:26px}
.poses{display:grid;grid-template-columns:repeat(3,1fr);gap:22px}.poses div{border-radius:22px;padding:18px;display:grid;place-items:center;margin-bottom:8px;border:1px solid var(--line)}.poses .dark{background:var(--page)}.poses .light{background:#f5e2de}.poses img{width:230px;height:221px}
.scenes{display:grid;grid-template-columns:repeat(2,1fr);gap:20px}.scenes div{display:grid;grid-template-columns:1fr 1fr;overflow:hidden;border-radius:18px;margin-bottom:6px}.scenes img{width:100%;height:170px;object-fit:cover;display:block}
@media(max-width:900px){section{padding:28px 18px}.two,.controls{grid-template-columns:1fr}.poses,.scenes{grid-template-columns:1fr}.sizes{flex-wrap:wrap}}
</style>
${Object.entries(sections).map(([id, inside]) => `<section id="${id}">${inside}</section>`).join("\n")}
</html>
`);

// ---- The pictures ----

if (process.argv[2] === "pictures") {
  const chrome = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
  const profile = `${tmpdir()}/midmari-design`;
  const program = spawn(chrome, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run"]);
  const address = await new Promise((found) => {
    let text = "";
    program.stderr.on("data", (data) => {
      const match = (text += data).match(/ws:\/\/\S+/);
      if (match) found(match[0]);
    });
  });
  const socket = new WebSocket(address);
  await new Promise((open) => (socket.onopen = open));
  const waits = new Map();
  socket.onmessage = ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    if (error) throw new Error(error.message);
    waits.get(id)?.(result);
  };
  let last = 0;
  const ask = (method, params, sessionId) => new Promise((done) => (waits.set(++last, done), socket.send(JSON.stringify({ id: last, method, params, sessionId }))));
  const { targetId } = await ask("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await ask("Target.attachToTarget", { targetId, flatten: true });
  await ask("Emulation.setDeviceMetricsOverride", { width: 1200, height: 1000, deviceScaleFactor: 1.5, mobile: false }, sessionId);
  await ask("Page.navigate", { url: `file://${HERE}index.html` }, sessionId);
  await new Promise((done) => setTimeout(done, 2500));
  mkdirSync(`${HERE}samples`, { recursive: true });
  for (const id of Object.keys(sections)) {
    const place = `JSON.stringify((r => ({ x: r.x, y: r.y + scrollY, width: r.width, height: r.height }))(document.getElementById("${id}").getBoundingClientRect()))`;
    const { result } = await ask("Runtime.evaluate", { expression: place, returnByValue: true }, sessionId);
    const { data } = await ask("Page.captureScreenshot", { format: "webp", quality: 88, captureBeyondViewport: true, clip: { ...JSON.parse(result.value), scale: 1 } }, sessionId);
    writeFileSync(`${HERE}samples/${id}.webp`, Buffer.from(data, "base64"));
  }
  program.kill();
  process.exit();
}
