// QA B12: a hotkey toast is never cut off. The toast window (src-tauri/src/hud.rs TOAST_BOX) is
// a fixed box near the cursor; the toast is drawn at its own size in its top-left corner and its
// words wrap (src/Hud.svelte) instead of being cut with an ellipsis. At 248 × 40 with one line,
// 22 of the 104 toasts (13 kinds × 7 languages and the pseudo-locale) were cut. This checks the
// rules that keep them whole, and that the longest toast of every language fits the box on at
// most three lines at a conservative glyph width (a render at the real size is in the PR).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (f) => readFileSync(join(root, f), "utf8");

const hudRs = read("src-tauri/src/hud.rs");
const box = hudRs.match(/const TOAST_BOX: \(f64, f64\) = \(([\d.]+), ([\d.]+)\);/);
const hudTs = read("src/lib/hud.ts");
const keys = [...hudTs.slice(hudTs.indexOf("TOAST_KEYS"), hudTs.indexOf("};", hudTs.indexOf("TOAST_KEYS"))).matchAll(/: "([\w.]+)"/g)].map((m) => m[1]);
const svelte = read("src/Hud.svelte");
const css = svelte.slice(svelte.indexOf("<style>"));
const rule = (sel) => [...css.matchAll(new RegExp(`\\n  ${sel.replace(/[.]/g, "\\.")} \\{([^}]*)\\}`, "g"))].map((m) => m[1]).join("\n");

test("the toast window is a box larger than one 248 × 40 line", () => {
  assert.ok(box, "TOAST_BOX in hud.rs");
  assert.ok(Number(box[1]) >= 300 && Number(box[2]) >= 80, `TOAST_BOX ${box[1]} × ${box[2]}`);
});

test("the toast is drawn at its own size and its words wrap, never cut", () => {
  assert.doesNotMatch(rule(".toast"), /(^|[^-])(height|width):\s*100v[hw]/m);
  assert.match(rule(".toast"), /max-width:\s*100vw/);
  const words = rule(".toast .t");
  assert.doesNotMatch(words, /nowrap|ellipsis/);
});

test("the longest toast of every language fits the box on three lines", () => {
  assert.ok(keys.length >= 10, "TOAST_KEYS");
  const [w, h] = [Number(box[1]), Number(box[2])];
  // The words' room: the box less the padding and the icon; three lines of the 14 px HUD text.
  const room = (w - 2 * 12 - 18 - 8) * 3;
  assert.ok(h >= 3 * 20 + 2 * 4, "three lines are tall enough");
  for (const file of readdirSync(join(root, "src/lib/i18n/locales"))) {
    const src = read(join("src/lib/i18n/locales", file));
    for (const key of keys) {
      const m = src.match(new RegExp(`"${key.replace(/[.]/g, "\\.")}": "([^"]*)"`));
      if (!m) continue; // falls back to English
      // CJK glyphs are about a full em (14 px); Latin and Cyrillic about 0.6 em at most.
      const px = [...m[1]].reduce((s, c) => s + (/[　-鿿가-힯＀-￯]/.test(c) ? 14 : 8.4), 0);
      assert.ok(px <= room, `${file} ${key}: "${m[1]}" needs ${Math.round(px)} px of ${room}`);
    }
  }
});
