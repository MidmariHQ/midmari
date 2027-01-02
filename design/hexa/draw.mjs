#!/usr/bin/env node
// Draws Hexa in each pose, from its joints and a few colors.
//
//     node design/hexa/draw.mjs
//
// A pose is a function from a tick to a drawing. There are 20 ticks in a second. Ticks with the same drawing share a cell.
// - design/hexa/<pose>.svg is whole and moves by itself, for a page or a slide. At the address <pose>.svg#still it does not move.
// - crates/app/ui/hexa/<pose>.svg has all cells side by side, and frames.slint there says which cell each tick shows.

import { mkdirSync, readdirSync, unlinkSync, writeFileSync } from "node:fs";

const HERE = new URL(".", import.meta.url).pathname;
const APP = `${HERE}../../crates/app/ui/hexa/`;

const [SKIN, SHADE, GLOSS, FACE] = ["#ff8791", "#ef4b6c", "#ffd5bd", "#59213e"];
const [SHIRT, SLEEVE, COLLAR] = ["#fff3d5", "#fbe3c3", "#dcb9a6"];
const [CLOTH, CLOTH_FAR, CLOTH_DEEP] = ["#a2487a", "#8a3a68", "#6d2a50"];
const [WOOD, WOOD_FAR, STEEL, PINK] = ["#b9566a", "#8f3a55", "#c98aa6", "#f3a9c8"];

// ---- Numbers ----

const n = (value) => String(Math.round(value * 100) / 100);
const rad = (deg) => (deg * Math.PI) / 180;
const mix = (a, b, part) => a + (b - a) * part;
const between = (a, b, part) => [mix(a[0], b[0], part), mix(a[1], b[1], part)];
const add = (a, b) => [a[0] + b[0], a[1] + b[1]];
const soft = (part) => {
  const t = Math.min(1, Math.max(0, part));
  return t * t * (3 - 2 * t);
};
const turn = (phase) => Math.PI * 2 * phase;
/** From 0 to 1 and back, once in a number of ticks. */
const there = (tick, period) => (1 - Math.cos(turn(tick / period))) / 2;
/** The point at a length from another one. An angle of 0 points down, and a quarter turn points to the right. */
const step = ([x, y], length, angle) => [x + Math.sin(angle) * length, y + Math.cos(angle) * length];
/** Where an elbow or a knee is, between two points that both parts of a limb must reach. `way` is the side it bends to. */
function joint(a, b, first, second, way) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const far = Math.min(first + second - 0.01, Math.max(Math.abs(first - second) + 0.01, Math.hypot(dx, dy)));
  const bend = Math.acos((first ** 2 + far ** 2 - second ** 2) / (2 * first * far));
  return step(a, first, Math.atan2(dx, dy) + way * bend);
}

// ---- Shapes ----

/** The outline of two circles and all between them, such as a part of an arm. */
function limb(a, ra, b, rb, color) {
  const along = Math.atan2(b[1] - a[1], b[0] - a[0]);
  const open = Math.acos(Math.max(-1, Math.min(1, (ra - rb) / Math.max(1, Math.hypot(b[0] - a[0], b[1] - a[1])))));
  const on = ([x, y], r, angle) => `${n(x + Math.cos(angle) * r)} ${n(y + Math.sin(angle) * r)}`;
  return `<path d="M${on(a, ra, along + open)}A${ra} ${ra} 0 1 1 ${on(a, ra, along - open)}L${on(b, rb, along - open)}A${rb} ${rb} 0 0 1 ${on(b, rb, along + open)}Z" fill="${color}"/>`;
}
/** A trouser leg from the knee: round at the knee, and straight at the hem, which lies over the shoe. */
function shin([x, y], r, end, wide, color) {
  const along = Math.atan2(end[1] - y, end[0] - x);
  const on = (angle, far) => [x + Math.cos(along + angle) * far, y + Math.sin(along + angle) * far];
  const [left, right] = [-1, 1].map((way) => [end[0] - Math.sin(along) * wide * way, end[1] + Math.cos(along) * wide * way]);
  const up = (q, far) => between(q, [q[0] - Math.cos(along), q[1] - Math.sin(along)], far);
  const text = (q) => q.map(n).join(" ");
  return `<path d="M${text(on(Math.PI / 2, r))}A${r} ${r} 0 0 1 ${text(on(-Math.PI / 2, r))}L${text(up(left, 1.2))}Q${text(left)} ${text(between(left, right, 0.1))}L${text(between(right, left, 0.1))}Q${text(right)} ${text(up(right, 1.2))}Z" fill="${color}"/>`;
}
const line = (d, width = 3.6, color = FACE) =>
  `<path d="${d}" stroke="${color}" stroke-width="${width}" fill="none" stroke-linecap="round" stroke-linejoin="round"/>`;
const moved = ([x, y], angle, drawing) => `<g transform="translate(${n(x)} ${n(y)})${angle ? ` rotate(${n(angle)})` : ""}">${drawing}</g>`;
const box = (x, y, w, h, r, color) => `<rect x="${n(x)}" y="${n(y)}" width="${w}" height="${h}" rx="${r}" fill="${color}"/>`;

const sleeve = (shoulder, elbow, right) => limb(shoulder, 7.2, elbow, 6.2, right ? GLOSS : SLEEVE);
const lower = (elbow, hand, right) => limb(elbow, 4.6, hand, 5.4, right ? SHADE : SKIN);

/** The hexagon of the start button. */
function hexagon(cx, cy, size, rounds) {
  const w = size * 0.866;
  const corners = [[0, -size], [w, -size / 2], [w, size / 2], [0, size], [-w, size / 2], [-w, -size / 2]];
  const toward = (a, b, length) => between(a, b, length / Math.hypot(b[0] - a[0], b[1] - a[1]));
  return `${corners
    .map((q, i) => {
      const [f, t] = [toward(q, corners.at(i - 1), rounds[i]), toward(q, corners[(i + 1) % 6], rounds[i])];
      return `${i ? "L" : "M"}${n(cx + f[0])} ${n(cy + f[1])}Q${n(cx + q[0])} ${n(cy + q[1])} ${n(cx + t[0])} ${n(cy + t[1])}`;
    })
    .join("")}Z`;
}
const HEAD = hexagon(100, 59, 42, [9, 9, 11, 19, 11, 9]);

// Parts that are the same in every cell stand once in the file. A "~" becomes the name of the pose, so two files fit on one page.
const DEFS = {
  clip: `<clipPath id="clip~"><path d="${HEAD}"/></clipPath>`,
  // The head, without a face. Its jaw is rounder than the rest.
  head: `<g id="head~"><path d="${HEAD}" fill="${SKIN}"/><path d="M119 10Q125 58 115 100H150V10Z" fill="${SHADE}" clip-path="url(#clip~)"/></g>`,
  gloss: `<g id="gloss~">${line("M71 46Q71 41 75 38.5L81 35", 4.2, GLOSS)}</g>`,
  band: `<g id="band~" clip-path="url(#clip~)"><path d="M60 38.4Q100 47 140 38.4V46.9Q100 55.5 60 46.9Z" fill="${SHIRT}"/></g>`,
  torso:
    `<g id="torso~"><path d="M88 101C92 104 108 104 112 101L113 115L112 130L107 143.1L105.9 143.13C95.53 143.55 82 142.84 82 141L78.5 113C78 107 81 102.5 88 101Z" fill="${SHIRT}"/>` +
    `<path d="M112 101C119 102.5 122 107 121.5 113L118 141C118 142.16 112.61 142.87 105.9 143.13C111 130 112 115 110.5 101.8Z" fill="${GLOSS}"/>` +
    `<path d="M89 84C89 95 90 98 86.5 102C92 109.5 108 109.5 113.5 102C110 98 111 95 111 84Z" fill="${SKIN}"/><path d="M89 84L89.3 96C94 102.5 106 102.5 110.7 96L111 84Z" fill="#e0506c"/>` +
    `${line("M86.5 102C92 109.5 108 109.5 113.5 102", 2.8, COLLAR)}</g>`,
};
const use = (name) => `<use href="#${name}~"/>`;

const SMILE = line("M91 73Q97 79.5 103 73");
const CHEER = [80, 100].map((x) => line(`M${x} 60Q${x + 7} 50 ${x + 14} 60`)).join("") + `<path d="M89 70H105C105 82 89 82 89 70Z" fill="${FACE}"/>`;
const CALM = [80, 100].map((x) => line(`M${x} 55Q${x + 7} 62 ${x + 14} 55`)).join("");
const GLASSES =
  `<g fill="none" stroke="${FACE}" stroke-width="2.6"><circle cx="87" cy="59" r="9.5"/><circle cx="107" cy="59" r="9.5"/>` +
  `<path d="M96.5 58Q97 56.5 97.5 58M77.5 57L66 54M116.5 57L130 54"/></g>`;
const eyes = (y = 57, aside = 0, shut = false) =>
  [87, 107].map((x) => (shut ? line(`M${x - 4 + aside} ${y + 1}H${x + 4 + aside}`) : line(`M${n(x + aside)} ${y - 5}V${y + 5}`, 6.4))).join("");

/** The head with a face, turned around the neck. `aside` moves the face to where Hexa looks. */
const head = (face, { tilt = 0, band = false, aside = 0 } = {}) =>
  `<g transform="rotate(${n(tilt)} 100 97)translate(100 99.5)scale(.65)translate(-100 -101)">${use("head")}${use(band ? "band" : "gloss")}` +
  `<g${aside ? ` transform="translate(${aside})"` : ""}><circle cx="76" cy="71" r="5" fill="${GLOSS}"/><circle cx="118" cy="71" r="5" fill="${GLOSS}"/>${face}</g></g>`;

const SHOE = "M-5 -7C-7.4 -3.5 -8 1 -7 4H13C14 -0.5 8 -1.5 4 -7Z";
const SOLE = "M-7.5 2.5H13.5C13.5 5 12 6 10 6H-5C-7 6 -7.5 5 -7.5 2.5Z";
const shoe = (ankle, angle, way = 1, far = false) =>
  `<g transform="translate(${n(ankle[0])} ${n(ankle[1])})rotate(${n(angle)})scale(${way} 1)"><path d="${SHOE}" fill="${far ? COLLAR : SHIRT}"/><path d="${SOLE}" fill="${far ? "#b9788a" : SHADE}"/></g>`;

const shadow = (wide, part = 1) => `<ellipse cx="100" cy="174" rx="${n(wide * part)}" ry="${n(5 * part)}" fill="#2a0d22" opacity=".4"/>`;

/** The legs from the front. The body goes down by `dip` and the knees go out. The feet leave the ground by `up`. */
function legs(dip = 0, up = 0) {
  const one = (right) => {
    const way = right ? 1 : -1;
    const [top, foot] = [[100 + 7.5 * way, 122 + dip - up], [100 + 11 * way, 168 - up]];
    const knee = [100 + (9.5 + dip * 0.7) * way, 144 + dip * 0.55 - up];
    const cloth = right ? CLOTH_FAR : CLOTH;
    return (
      shoe(foot, 0, way) + limb(top, 8.6, knee, 6.8, cloth) + shin(knee, 6.8, add(foot, [-0.6 * way, -3.4]), 6.6, cloth)
    );
  };
  // The trousers go up under the shirt, so no gap shows when the body moves.
  const y = dip - up;
  return (
    one(false) + `<path d="M83.9 ${n(103 + y)}H100V${n(128 + y)}H83.9Z" fill="${CLOTH}"/><path d="M98.9 ${n(103 + y)}H116.1V${n(122 + y)}H98.9Z" fill="${CLOTH_FAR}"/>` + one(true)
  );
}

const [LEFT, RIGHT] = [[84, 110], [116, 110]];
const big = (drawing) => `<g transform="translate(100 174)scale(1.1)translate(-100 -174)">${drawing}</g>`;
/** Hexa from the front: the legs, and a body that stands on them. */
const front = (body, { dip = 0, up = 0, wide = 40, before = "" } = {}) =>
  shadow(wide, 1 - up / 30) + big(legs(dip, up) + `<g transform="translate(0 ${n(-17 + dip - up)})">${body}</g>${before}`);
const arm = (shoulder, elbow, hand, right) => lower(elbow, hand, right) + sleeve(shoulder, elbow, right);

// ---- Things ----

const DESK =
  `<path d="M57 126V171M143 126V171" stroke="${STEEL}" stroke-width="5" stroke-linecap="round"/>` + box(46, 120, 108, 8, 4, WOOD) + box(50, 125.5, 100, 2.5, 1.25, WOOD_FAR);
const LAPTOP =
  box(83, 96, 34, 23, 3.5, "#f0c9b8") + `<path d="M109 96H113.5A3.5 3.5 0 0 1 117 99.5V115.5A3.5 3.5 0 0 1 113.5 119H106Z" fill="#dcb0a4"/>` +
  `<path d="${hexagon(100, 107.5, 5, Array(6).fill(1.2))}" fill="${SHADE}"/>` + box(77, 117.5, 46, 3.4, 1.7, "#fbe3d6");
const BOOK =
  `<path d="M100 121C93 117.5 84 117.5 76.5 119.5V99.5C84 97.5 93 98.5 100 103Z" fill="${CLOTH}"/><path d="M100 121C107 117.5 116 117.5 123.5 119.5V99.5C116 97.5 107 98.5 100 103Z" fill="${CLOTH_FAR}"/>` +
  `<path d="M100 103V121" stroke="${CLOTH_DEEP}" stroke-width="1.6"/>${line("M83 104.5Q88 103.8 92 105", 2, GLOSS)}`;
const PAGES = `<path d="M100 121C93 116.5 84 116 78.5 117.5V97C84 95.5 93 96 100 100.5C107 96 116 95.5 121.5 97V117.5C116 116 107 116.5 100 121Z" fill="${SHIRT}"/>`;
const CUP =
  `<path d="M109 117a6 6 0 0 1 0 11" fill="none" stroke="${CLOTH_FAR}" stroke-width="3.6"/>` +
  `<path d="M88 112H110V122A10 10 0 0 1 100 132H98A10 10 0 0 1 88 122Z" fill="${CLOTH_FAR}"/><ellipse cx="99" cy="112" rx="11" ry="2.8" fill="#752939"/>`;
const DUMBBELL =
  `<path d="M-14 0H14" stroke="${STEEL}" stroke-width="3"/>` +
  [[-1, "#d9a7e0"], [1, "#b57fc0"]].map(([way, color]) => box(way * 10 - 2.5, -7, 5, 14, 2.2, color) + box(way * 14.5 - 2, -5, 4, 10, 1.8, color)).join("");

// ---- The gait ----

const [THIGH, SHIN] = [47, 46];
// How far each joint bends through one stride, in degrees, from the moment the heel lands: the thigh forward, the knee,
// and the toes up. The places between are smooth, because each curve becomes a few waves.
const GAITS = {
  walk: {
    thigh: [[0, 29], [0.1, 24], [0.2, 14], [0.3, 4], [0.4, -5], [0.5, -10], [0.6, -3], [0.7, 14], [0.8, 27], [0.9, 32]],
    knee: [[0, 6], [0.07, 14], [0.15, 19], [0.3, 10], [0.4, 6], [0.5, 13], [0.6, 36], [0.72, 61], [0.82, 42], [0.92, 11]],
    toes: [[0, 0], [0.07, -6], [0.2, 3], [0.3, 7], [0.45, 11], [0.55, -2], [0.62, -17], [0.72, -6], [0.82, 1], [0.92, 1]],
    stands: 0.6, hips: { height: 97, bounce: 1.8, low: 0.05 }, waves: 7,
    lean: [3, 0.9, 0.05], upper: [3, 21, 0], fore: [20, 10, 0.07],
  },
  run: {
    thigh: [[0, 36], [0.1, 30], [0.2, 15], [0.3, 0], [0.38, -10], [0.46, -9], [0.56, 7], [0.66, 29], [0.76, 46], [0.86, 50], [0.94, 43]],
    knee: [[0, 18], [0.08, 32], [0.15, 39], [0.25, 31], [0.35, 19], [0.45, 36], [0.55, 76], [0.65, 102], [0.72, 104], [0.82, 78], [0.92, 34]],
    toes: [[0, 4], [0.1, 14], [0.18, 21], [0.28, 5], [0.36, -20], [0.46, -19], [0.6, -2], [0.8, 5]],
    stands: 0.36, hips: { height: 95, bounce: 3.6, low: 0.17 }, waves: 6,
    lean: [10, 1.8, 0.16], upper: [-10, 37, 0], fore: [92, 15, 0.06],
  },
};
const SAMPLES = Array.from({ length: 120 }, (_, i) => i / 120);

/** The waves that come closest to the values through a stride. */
function waves(points, many) {
  const value = (p) => {
    const next = points.findIndex(([when]) => when > p);
    const [from, a] = points.at(next === -1 ? -1 : next - 1);
    const [to, b] = next === -1 ? [1, points[0][1]] : points[next];
    return mix(a, b, soft((p - from) / (to - from)));
  };
  const mean = (weigh) => SAMPLES.reduce((sum, p) => sum + value(p) * weigh(p), 0) / SAMPLES.length;
  const middle = mean(() => 1);
  const parts = Array.from({ length: many }, (_, i) => [i + 1, 2 * mean((p) => Math.cos(turn((i + 1) * p))), 2 * mean((p) => Math.sin(turn((i + 1) * p)))]);
  return (p) => parts.reduce((sum, [k, a, b]) => sum + a * Math.cos(turn(k * p)) + b * Math.sin(turn(k * p)), middle);
}

/** Hexa from the side, at each moment of a stride. */
function gait({ thigh, knee, toes, stands, hips, waves: many, lean, upper, fore }) {
  const [thighAt, kneeAt, toesAt] = [thigh, knee, toes].map((points) => waves(points, many));
  const height = (p) => hips.height - hips.bounce * Math.cos(turn(2 * (p - hips.low)));
  // The hips turn with the leg.
  const sway = (p) => Math.cos(turn(p - 0.94));
  const lowest = (y, heel) => y + Math.max(...[[-15, 12], [27, 12]].map(([a, b]) => a * Math.sin(heel) + b * Math.cos(heel)));
  const hang = (p) => {
    const [up, bend] = [thighAt(p), kneeAt(p)];
    const [x, y] = step(step([2.4 * sway(p), -height(p)], THIGH, rad(up)), SHIN, rad(up - bend));
    return { x, y, heel: rad(bend - up - toesAt(p)) };
  };
  // The ground moves as fast as a foot that stands.
  const [first, last] = [stands * 0.15, stands * 0.75].map((p) => hang(p).x);
  const pace = (first - last) / (stands * 0.6);
  const foot = (own) => {
    const { x, y, heel } = hang(own);
    const p = own > 0.8 ? own - 1 : own;
    const gap = lowest(y, heel);
    const held = soft((p + 0.1) / 0.1) * (1 - soft((p - stands + 0.06) / 0.14));
    const flat = soft((p + 0.06) / 0.08) * (1 - soft((p - stands * 0.8) / 0.16));
    return { x: mix(x, (first + last) / 2 - pace * (p - stands * 0.45), flat), y: y - mix(Math.max(0, gap), gap, held), heel };
  };
  // The legs have their own measure: 2 of it are 1 unit of the drawing. The ground is at 174.
  const at = ([x, y]) => [100 + x / 2, 174 + y / 2];
  return (phase, face, band) => {
    const wave = ([middle, size, late]) => middle + size * Math.cos(turn(2 * (phase - late)));
    const hip = [0, -height(phase)];
    const bow = rad(wave(lean));
    const shoulder = step(at(hip), -32, -bow);
    const leg = (own, far) => {
      const top = [hip[0] + 2.4 * sway(own), hip[1]];
      const { x, y, heel } = foot(own);
      const ankle = [x, y];
      const bend = joint(top, ankle, THIGH, SHIN, 1);
      // A foot that the leg cannot reach stays at the end of the leg.
      const angle = Math.atan2(ankle[0] - bend[0], ankle[1] - bend[1]);
      const [t, k, a] = [top, bend, step(bend, SHIN, angle)].map(at);
      const cloth = far ? CLOTH_DEEP : CLOTH;
      return shoe(a, (heel * 180) / Math.PI, 1, far) + limb(t, 8.8, k, 6.8, cloth) + shin(k, 6.8, between(k, a, 0.86), 6.4, cloth);
    };
    const hand = (own, far) => {
      const swing = (late) => -Math.cos(turn(own - 0.95 - late));
      const from = add(shoulder, [-1.5 * sway(own), 1]);
      const first = rad(upper[0] + upper[1] * swing(upper[2]));
      const elbow = step(from, 17, first);
      const end = step(elbow, 17, first + rad(fore[0] + fore[1] * swing(fore[2])));
      return limb(elbow, 4.6, end, 5.2, far ? "#d94a68" : SKIN) + limb(from, 7, elbow, 6, far ? COLLAR : SLEEVE);
    };
    // The marks on the ground go back with the foot that stands.
    const gap = pace / 2 / Math.max(1, Math.round(pace / 2 / 34));
    const from = 100 - 1.5 * gap - ((phase * pace) / 2) % gap;
    const marks = [0, 1, 2, 3].map((k) => [from + k * gap, Math.min(1, Math.max(0, (52 - Math.abs(from + k * gap - 100)) / 16))]).filter(([, seen]) => seen > 0);
    return big(
      `<ellipse cx="100" cy="174" rx="36" ry="4.5" fill="#2a0d22" opacity=".4"/>` +
        marks.map(([x, seen]) => `<path d="M${n(x - 5)} 181H${n(x + 5)}" stroke="${STEEL}" stroke-width="3" stroke-linecap="round" opacity="${n(seen * 0.8)}"/>`).join("") +
        hand(phase + 0.5, true) + leg(phase + 0.5 > 1 ? phase - 0.5 : phase + 0.5, true) + leg(phase, false) +
        moved(shoulder, (bow * 180) / Math.PI, SIDE) +
        moved(add(shoulder, [-98.5, -106]), 0, head(face, { tilt: (bow * 90) / Math.PI, band, aside: 9 })) + hand(phase, false),
    );
  };
}
const [WALK, RUN] = [gait(GAITS.walk), gait(GAITS.run)];

// ---- The poses ----

// The neck and the shirt from the side, from the shoulder down.
const SIDE =
  `<path d="M-7 -22V-10C-7 -4 9 -4 9 -10V-22Z" fill="#e0506c"/>` +
  `<path d="M-8 -9.5C-4 -4.5 6 -4.5 9.5 -8.5C13 -5 14 1 13.8 7L12.8 33C12.8 35.5 -13 35.5 -13 33L-14 9C-14.5 0 -12.5 -7 -8 -9.5Z" fill="${SHIRT}"/>` +
  `<path d="M9.5 -8.5C13 -5 14 1 13.8 7L12.8 33C12.8 34.2 8 34.8 4 34.9C8 22 10 6 9.5 -8.5Z" fill="${GLOSS}"/>${line("M-8 -9.5C-4 -4.5 6 -4.5 9.5 -8.5", 2.8, COLLAR)}`;
const HANGING = arm(LEFT, [70, 127], [74, 146], false);

/** Ticks in a cycle, the drawing at a tick, and for eyes that read, how far they look aside at a tick. They glide over the drawing. */
const POSES = {
  // The hand goes from side to side, and the head goes with it. At the end of every fourth wave, the eyes shut for a moment.
  waves: [80, (tick) => {
    const part = there(tick, 20);
    const elbow = [138, 117];
    const hand = step(elbow, 28.6, rad(mix(140, 176, part)));
    const shut = tick % 80 === 70 || tick % 80 === 71;
    return front(HANGING + use("torso") + arm(RIGHT, elbow, hand, true) + head(eyes(57, 0, shut) + SMILE, { tilt: mix(-3, 3, shut ? 1 : part) }));
  }],
  // A jump: down in the knees, up, and down again. The arms push up with the legs.
  cheers: [22, (tick) => {
    const air = tick >= 5 && tick <= 16 ? (tick - 5) / 11 : -1;
    const up = air < 0 ? 0 : 12 * 4 * air * (1 - air);
    const bend = tick < 5 ? [1, 3.5, 5.5, 4.5, 1.5][tick] : tick > 16 ? [1.5, 4.5, 3.5, 1.5, 0.5][tick - 17] : 0;
    const high = Math.min(1, up / 9) - bend / 5.5;
    const hand = (way) => [100 + (50 + 2 * high) * way, 79 - 8 * high];
    const body = [-1, 1].map((way) => {
      const shoulder = way < 0 ? LEFT : RIGHT;
      return arm(shoulder, joint(shoulder, hand(way), 24.7, 28.5, -way), hand(way), way > 0);
    }).join("");
    return front(body + use("torso") + head(CHEER), { dip: bend, up });
  }],
  // The cup goes up to the mouth, stays there for a sip, and comes down.
  rests: [120, (tick) => {
    const lift = tick < 60 ? 0 : tick < 74 ? soft((tick - 60) / 14) : tick < 94 ? 1 : tick < 108 ? soft((108 - tick) / 14) : 0;
    const high = Math.round(lift * 9) / 9;
    const sips = tick >= 74 && tick < 94;
    const cup = -27 * high;
    const steam = high ? "" : (() => {
      const late = (Math.floor(tick / 3) % 10) / 10;
      return `<g stroke="${FACE}" stroke-width="2.4" stroke-linecap="round" fill="none" opacity="${n(0.6 * Math.sin(Math.PI * late))}">${[96, 102].map((x) => `<path d="M${x} ${n(109 - 7 * late)}q-2-2 0-4"/>`).join("")}</g>`;
    })();
    const arms = [LEFT, RIGHT].map((shoulder, right) => {
      const hand = [right ? 111 : 88, 123 + cup];
      const elbow = [100 + mix(30, 38, high) * (right ? 1 : -1), mix(129, 114, high)];
      return arm(shoulder, elbow, hand, !!right);
    }).join("");
    const mouth = sips ? "" : line("M92 72Q97 77 102 72");
    return front(use("torso") + head(CALM + mouth, { tilt: 0 }) + steam + `<g transform="translate(0 ${n(cup)})">${CUP}</g>` + arms, { dip: 0 });
  }],
  // The fingers scratch the head, which leans against them.
  puzzled: [72, (tick) => {
    const part = there(tick, 12);
    const elbow = [140, 101];
    const hand = add(elbow, [mix(-17, -14, part), mix(-19, -25, part)]);
    const shut = tick === 48 || tick === 49;
    return front(
      HANGING + use("torso") + head(eyes(57, 0, shut) + line("M91 77Q97 71 103 77"), { tilt: 5 }) + lower(elbow, hand, true) + sleeve(RIGHT, elbow, true) +
        line("M36 40V60", 7, SKIN) + `<circle cx="36" cy="73" r="4" fill="${SKIN}"/>`,
    );
  }],
  // The lower arms reach behind the screen, where the hands type in turn. The eyes glide along the text.
  works: [96, (tick) => {
    const arms = [LEFT, RIGHT].map((shoulder, right) => {
      const way = right ? 1 : -1;
      const press = 3.5 * there(tick + 4 * right, 8);
      return arm(shoulder, [100 + 31 * way, 124 - press * 0.3], [100 + 13 * way, 131 - press], !!right);
    }).join("");
    return front(use("torso") + head(SMILE) + arms, { wide: 62, before: DESK + LAPTOP });
  }, (tick) => 2.8 * Math.sin(turn(tick / 96))],
  // The eyes follow two lines, and then a page turns.
  studies: [124, (tick) => {
    const turns = tick >= 108 ? (tick - 108) / 16 : -1;
    const angle = (Math.PI * (Math.floor(turns * 8) + 0.5)) / 8;
    const tip = [100 + 22 * Math.cos(angle), 99 - 13 * Math.sin(angle)];
    const leaf = turns < 0 ? "" : `<path d="M100 101Q${n(mix(100, tip[0], 0.5))} ${n(tip[1] - 2)} ${n(tip[0])} ${n(tip[1])}V${n(tip[1] + 19)}L100 121Z" fill="#ffffff" stroke="${STEEL}" stroke-width="1.6" stroke-linejoin="round"/>`;
    const reach = turns < 0 ? 0 : Math.sin(angle);
    return front(
      use("torso") + head(GLASSES + line("M92 75Q97 78 102 75")) + arm(LEFT, [68, 126], [77, 128], false) + arm(RIGHT, [132, mix(126, 122, reach)], [mix(123, 112, reach), mix(128, 112, reach)], true),
      { wide: 62, before: DESK + PAGES + leaf + BOOK },
    );
  }, (tick) => {
    // Along a line, and back to the start of the next one. The eyes go back once more while the page turns.
    const at = tick % 54;
    return 3 * (tick >= 108 ? 1 - 2 * soft((tick - 108) / 15) : at < 44 ? (at / 44) * 2 - 1 : tick < 54 ? 1 - 2 * soft((at - 44) / 9) : 1);
  }],
  // One dumbbell goes up while the other one comes down.
  trains: [36, (tick) => {
    const part = there(tick, 36);
    const arms = [LEFT, RIGHT].map((shoulder, right) => {
      const way = right ? 1 : -1;
      const up = right ? 1 - part : part;
      const elbow = [100 + 30 * way, 127];
      // The lower arm turns toward the person who looks, so it is short halfway, and then it is in front of the sleeve.
      const hand = [elbow[0] + 4 * way, elbow[1] + 20 * Math.cos(Math.PI * up)];
      const parts = [moved(hand, 0, DUMBBELL) + lower(elbow, hand, !!right), sleeve(shoulder, elbow, !!right)];
      return (up > 0.4 ? parts.reverse() : parts).join("");
    }).join("");
    return front(use("torso") + head(eyes(60) + line("M91 74Q97 77.5 103 74"), { band: true, tilt: mix(-2.5, 2.5, part) }) + arms);
  }],
  walks: [20, (tick) => WALK(tick / 20, eyes(58) + SMILE, false)],
  runs: [14, (tick) => RUN(tick / 14, eyes(61) + line("M91 74Q97 82 103 74"), true)],
};

// Paper that falls around a jump: its place, its turn, how late it is, and its color.
const CONFETTI = [
  [30, 48, 24, 0.2, GLOSS], [44, 20, -30, 0.8, SHADE], [74, 4, 10, 1.3, PINK], [126, 4, 70, 0.5, SKIN],
  [156, 18, 35, 1.7, GLOSS], [172, 50, -16, 1, PINK], [24, 84, 60, 1.5, SHADE], [178, 86, -50, 0.1, SKIN],
];

// ---- The files ----

const COLUMNS = 4;
const round = (drawing) => drawing.replace(/-?\d+\.\d{3,}/g, n);
const order = {};
const counts = {};
mkdirSync(APP, { recursive: true });
for (const [dir, end] of [[APP, ".svg"], [HERE, ".svg"]]) for (const old of readdirSync(dir)) if (old.endsWith(end)) unlinkSync(dir + old);
const looks = {};
for (const [name, [ticks, draw, look]] of Object.entries(POSES)) {
  const cells = [];
  order[name] = Array.from({ length: ticks }, (_, tick) => {
    const drawing = round(draw(tick));
    const same = cells.indexOf(drawing);
    return same >= 0 ? same : cells.push(drawing) - 1;
  });
  const rows = Math.ceil(cells.length / COLUMNS);
  counts[name] = rows;
  const defs = `<defs>${Object.entries(DEFS).filter(([part]) => part === "clip" || cells[0].includes(`#${part}~`)).map(([, d]) => d).join("")}</defs>`;
  const sheet = defs + cells.map((cell, i) => `<g transform="translate(${(i % COLUMNS) * 200} ${Math.floor(i / COLUMNS) * 200})">${cell}</g>`).join("");
  const own = (text) => text.replaceAll("~", `-${name}`);
  writeFileSync(`${APP}${name}.svg`, own(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${COLUMNS * 200} ${rows * 200}">${sheet}</svg>\n`));

  looks[name] = look ? Array.from({ length: ticks }, (_, tick) => n(look(tick))) : [];

  // The whole file moves the sheet behind a window of one cell.
  const keys = order[name]
    .map((cell, tick) => (tick && cell === order[name][tick - 1] ? "" : `${n((tick / ticks) * 100)}%{transform:translate(${-(cell % COLUMNS) * 200}px,${-Math.floor(cell / COLUMNS) * 200}px)}`))
    .join("");
  const paper = name !== "cheers" ? "" : CONFETTI.map(
    ([x, y, angle, late, color]) => `<g transform="translate(${x} ${y})rotate(${angle})"><rect class="paper" style="animation-delay:-${late}s" x="-4" y="-2.3" width="8" height="4.6" rx="2.3" fill="${color}"/></g>`).join("");
  const glance = look ? `<g transform="translate(100 174)scale(1.1)translate(-100 -174)translate(0 -17)translate(100 99.5)scale(.65)translate(-100 -101)"><g class="look">${eyes(60)}</g></g>` : "";
  const glides = looks[name].map((x, tick) => `${n((tick / ticks) * 100)}%{transform:translateX(${x}px)}`).join("");
  const style =
    `.sheet{animation:sheet ${ticks / 20}s step-end infinite}@keyframes sheet{${keys}}` +
    (look ? `.look{animation:look ${ticks / 20}s linear infinite}@keyframes look{${glides}to{transform:translateX(${looks[name][0]}px)}}` : "") +
    (paper && ".paper{animation:paper 2.4s ease-in-out infinite}@keyframes paper{50%{transform:translateY(9px) rotate(60deg)}}") + "#still:target *{animation:none!important}@media(prefers-reduced-motion:reduce){*{animation:none!important}}";
  writeFileSync(`${HERE}${name}.svg`, own(`<svg id="still" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 192"><style>${style}</style><g class="sheet">${sheet}</g>${glance}${paper}</svg>\n`));
}
writeFileSync(`${APP}frames.slint`, `// Drawn by design/hexa/draw.mjs, with the sheets beside this file.
export enum Pose { ${Object.keys(POSES).join(", ")} }

// The rows of cells in the sheet of a pose, and the cell that each tick shows. There are 20 ticks in a second.
// Eyes that read are not in the sheet: "looks" says how far aside they are at each tick.
export struct Frames { sheet: image, rows: int, cells: [int], looks: [float] }

export global HexaFrames {
    public pure function of(pose: Pose) -> Frames {
${Object.keys(POSES).map((name, i, all) => `        ${i < all.length - 1 ? `if (pose == Pose.${name}) { return ` : "return "}{ sheet: @image-url("${name}.svg"), rows: ${counts[name]}, cells: [${order[name].join(", ")}], looks: [${looks[name].join(", ")}] };${i < all.length - 1 ? " }" : ""}`).join("\n")}
    }
}
`);
