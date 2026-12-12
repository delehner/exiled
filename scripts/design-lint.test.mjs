import { test } from "node:test";
import assert from "node:assert/strict";
import { lint, lintSource } from "./design-lint.mjs";

const rules = (file, src) => lintSource(file, src).map((f) => f.rule);

test("the repository passes with no finding and no stale allowlist entry", () => {
  const { errors, stale } = lint();
  assert.deepEqual(errors, []);
  assert.deepEqual(stale, []);
});

test("legacy font sizes are caught, the v2 and HUD tokens are not", () => {
  assert.deepEqual(rules("src/lib/X.svelte", "<style>.a { font-size: var(--fs-sm); }</style>"), ["legacy-font-size"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<style>.a { font-size: var(--fs-2xs); }</style>"), ["legacy-font-size"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<style>.a { font-size: var(--fs-body); } .b { font-size: var(--hud-fs-sm); }</style>"), []);
});

test("imports of the old Icon component are caught, LucideIcon/GameIcon/CraftIcon are not", () => {
  assert.deepEqual(rules("src/lib/X.svelte", '<script>import Icon from "./Icon.svelte";</script>'), ["legacy-icon"]);
  assert.deepEqual(rules("src/lib/x.ts", 'import type { IconName } from "../Icon.svelte";'), ["legacy-icon"]);
  assert.deepEqual(
    rules("src/lib/X.svelte", '<script>import LucideIcon from "./ui/LucideIcon.svelte"; import GameIcon from "./GameIcon.svelte";</script>'),
    [],
  );
});

test("hard-coded colours are caught; tokens, entities and comments are not", () => {
  assert.deepEqual(rules("src/lib/X.svelte", "<style>.a { color: #c9a25a; }</style>"), ["hard-coded-color"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<style>.a { background: rgb(0 0 0 / 0.5); }</style>"), ["hard-coded-color"]);
  assert.deepEqual(rules("src/lib/X.svelte", '<div style="color: hsl(40 50% 50%)"></div>'), ["hard-coded-color"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<style>.a { color: var(--primary); }</style>"), []);
  assert.deepEqual(rules("src/lib/X.svelte", "{#each xs as x}<p>&#10003; <a href=\"#top\">x</a></p>{/each}"), []);
  assert.deepEqual(rules("src/lib/X.svelte", '<a href="#add">x</a>'), []);
  assert.deepEqual(rules("src/lib/x.ts", 'const c = "#fff";'), ["hard-coded-color"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<style>/* was #fff */ .a { color: var(--text); }</style>"), []);
});

test("glyph icons in a component are caught; typography, counts and comments are not", () => {
  assert.deepEqual(rules("src/lib/X.svelte", "<button>✓</button>"), ["glyph-icon"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<span>{a} → {b}</span>"), ["glyph-icon"]);
  assert.deepEqual(rules("src/lib/X.svelte", '<button aria-label="x">×</button>'), ["glyph-icon"]);
  assert.deepEqual(rules("src/lib/X.svelte", '<script>const ICON = "★";</script>'), ["glyph-icon"]);
  assert.deepEqual(rules("src/lib/X.svelte", "<span>Omen ×{n} · ×10 ≈ 3 – a › b…</span>"), []);
  assert.deepEqual(rules("src/lib/X.svelte", "<script>// ✓ confirms, ✕ cancels\n</script><!-- ▲ -->"), []);
});
