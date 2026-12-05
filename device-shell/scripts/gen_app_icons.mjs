#!/usr/bin/env node
// Render the apps grid and store icons to ui/assets/app-icons/*.png (192x192,
// shown at up to 96 px) from vendored open-source SVGs in
// ui/assets/app-icons/src/ (sources and licenses: ../ui/assets/app-icons/SOURCES.md).
//
// Two kinds of icon, one shape (a full disc) so the grid reads as one set:
// - Real services keep their real mark (Simple Icons, CC0) in the brand's own
//   colour, set on a disc the way the service's own app icon does it.
// - Our own apps are a top-to-bottom gradient disc of one hue (the bottom
//   about 20 % darker, never a second hue) with one bold white Lucide glyph
//   (ISC). The colour says which app it is; the glyph only has to read at a
//   glance from 50-80 cm, so strokes are heavier than Lucide's default.
//
// The renderer (@resvg/resvg-js) is not a project dependency: pass the
// node_modules directory that holds it.
//
//   npm install --prefix /tmp/icons @resvg/resvg-js
//   node device-shell/scripts/gen_app_icons.mjs /tmp/icons/node_modules

import { createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const modules = process.argv[2];
if (!modules) {
  console.error("usage: gen_app_icons.mjs <node_modules dir with @resvg/resvg-js>");
  process.exit(2);
}
const require = createRequire(join(resolve(modules), "noop.js"));
const { Resvg } = require("@resvg/resvg-js");

const HERE = dirname(fileURLToPath(import.meta.url));
const OUT = join(HERE, "..", "ui", "assets", "app-icons");
const SRC = join(OUT, "src");
const SIZE = 192;

// The inside of an <svg> element: its children, without the wrapper and the
// license comment (the license is recorded in SOURCES.md).
function inner(file) {
  const text = readFileSync(file, "utf8");
  const open = text.indexOf(">", text.indexOf("<svg")) + 1;
  const close = text.lastIndexOf("</svg>");
  return text.slice(open, close).replace(/<title>.*?<\/title>/s, "").trim();
}

// Simple Icons ship one path on a 24 x 24 box.
function brandPath(name) {
  const m = inner(join(SRC, "brand", `${name}.svg`)).match(/\sd="([^"]+)"/);
  if (!m) throw new Error(`no path in ${name}.svg`);
  return m[1];
}

// Own apps: gradient disc + white Lucide glyph. Lucide draws 2 px strokes on
// a 24 px grid; 2.6 keeps the glyph bold at the grid's 96 px and still open
// at the store's 48 px rows.
function ownIcon(glyph, top, bottom) {
  const scale = 4.3; // 24 -> 103 px of the 192 px disc
  const off = (SIZE - 24 * scale) / 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">
  <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="${top}"/><stop offset="1" stop-color="${bottom}"/>
  </linearGradient></defs>
  <circle cx="96" cy="96" r="96" fill="url(#g)"/>
  <g transform="translate(${off} ${off}) scale(${scale})" fill="none" stroke="#ffffff"
     stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">${inner(join(SRC, "glyph", `${glyph}.svg`))}</g>
</svg>`;
}

// A brand mark that is itself a disc with cut-outs (YouTube Music, Telegram,
// Spotify): the mark fills the whole icon and the disc underneath shows
// through the cut-outs (white for the first two, black for Spotify, as their
// own app icons have it).
function discMark(name, color, under) {
  const s = SIZE / 24;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">
  <circle cx="96" cy="96" r="94.5" fill="${under}"/>
  <path transform="scale(${s})" fill="${color}" d="${brandPath(name)}"/>
</svg>`;
}

// YouTube's mark is the red rounded rectangle with the play cut out: set on a
// white disc (the app icon's own white field), with the play white again.
// A faint rim keeps the white disc from dissolving into light-mode glass.
function youtube() {
  const w = 124;
  const s = w / 24;
  const off = (SIZE - w) / 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">
  <circle cx="96" cy="96" r="95" fill="#ffffff" stroke="#00000024" stroke-width="2"/>
  <path transform="translate(${off} ${off}) scale(${s})" fill="#FF0000" d="${brandPath("youtube")}"/>
</svg>`;
}

// File name -> drawing. Hues are spread so no two neighbours in the grid
// share one; every gradient stays inside its hue.
const ICONS = {
  "youtube": youtube(),
  "youtube-music": discMark("youtubemusic", "#FF0000", "#ffffff"),
  "telegram": discMark("telegram", "#26A5E4", "#ffffff"),
  "spotify": discMark("spotify", "#1ED760", "#000000"),

  "alarm": ownIcon("alarm-clock", "#FF6259", "#D63B32"),
  "hourglass": ownIcon("hourglass", "#FFA41F", "#D97C00"),
  "weather": ownIcon("cloud-sun", "#52B6FF", "#1F86E0"),
  "calendar": ownIcon("calendar-days", "#33CDB6", "#119C88"),
  "notebook": ownIcon("notebook-pen", "#FFC933", "#D99E00"),
  "note": ownIcon("sticky-note", "#FFC933", "#D99E00"),
  "checklist": ownIcon("list-checks", "#3DD162", "#1E9E43"),
  "convert": ownIcon("arrow-left-right", "#A57BFA", "#7A4ED9"),
  "gear": ownIcon("settings", "#8E8E95", "#5C5C63"),
  "tomato": ownIcon("target", "#F2559E", "#C72F75"),
  "home": ownIcon("house", "#6584FF", "#3B5AE0"),
  "radio": ownIcon("radio", "#4A4A50", "#1E1E22"),
};

for (const [name, svg] of Object.entries(ICONS)) {
  const png = new Resvg(svg, { fitTo: { mode: "width", value: SIZE } }).render().asPng();
  writeFileSync(join(OUT, `${name}.png`), png);
  console.log(`${name}.png`);
}
