// R-DESIGN: the in-game windows (HUD) look like the main overlay window (change hud-main-design).
// They draw from the same primitives of src/theme.css (.x-panel, .x-head, .x-logo, .x-display,
// .x-badge) and components (IconAction) as src/App.svelte, read only the shared tokens, and no
// text in them is smaller than 14 px. Fails when a HUD surface hand-rolls its own look again.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (f) => readFileSync(join(root, f), "utf8");

const HUD_FILES = ["src/Hud.svelte", "src/lib/GuidePill.svelte", "src/lib/PickPrompt.svelte", "src/Launcher.svelte"];
const MIN_PX = 14;

const theme = read("src/theme.css");
const rootBlock = theme.slice(theme.indexOf(":root {"), theme.indexOf("\n}", theme.indexOf(":root {")));

/** A token's size in px at the default text size (1rem = 16px), following var() chains. */
function tokenPx(name, seen = new Set()) {
  if (seen.has(name)) return null;
  seen.add(name);
  const m = rootBlock.match(new RegExp(`\\s${name.replace(/[-]/g, "\\-")}:\\s*([^;]+);`));
  if (!m) return null;
  return valuePx(m[1].trim(), seen);
}
function valuePx(v, seen = new Set()) {
  let m = v.match(/^var\((--[\w-]+)(?:,\s*([^)]+))?\)$/);
  if (m) return tokenPx(m[1], seen);
  m = v.match(/^([\d.]+)rem$/);
  if (m) return Number(m[1]) * 16;
  m = v.match(/^([\d.]+)px$/);
  if (m) return Number(m[1]);
  return null;
}
const style = (src) => {
  const i = src.indexOf("<style>");
  return i < 0 ? "" : src.slice(i, src.indexOf("</style>"));
};
const markup = (src) => src.slice(0, src.indexOf("<style>") < 0 ? src.length : src.indexOf("<style>"));

test("the shared primitives exist in theme.css and the main window uses them", () => {
  for (const cls of [".x-panel", ".x-head", ".x-logo", ".x-display", ".x-brand", ".x-badge", ".x-chip"]) {
    assert.match(theme, new RegExp(`\\n  \\${cls} \\{`), `theme.css defines ${cls}`);
  }
  const app = markup(read("src/App.svelte"));
  for (const cls of ["x-panel", "x-head", "x-logo", "x-display x-brand"]) assert.ok(app.includes(cls), `App.svelte uses ${cls}`);
});

test("every HUD surface uses the main window's primitives, not a lookalike", () => {
  const need = {
    "src/lib/GuidePill.svelte": ["x-panel", "x-head", "x-logo", "x-display", "<IconAction", "x-chip"],
    "src/lib/PickPrompt.svelte": ["x-panel", "x-head", "x-logo", "x-display", "<IconAction"],
    "src/Hud.svelte": ['class="pill x-badge', 'class="tag x-badge', "x-logo"],
    "src/Launcher.svelte": ["x-logo"],
  };
  for (const [file, parts] of Object.entries(need)) {
    const m = markup(read(file));
    for (const p of parts) assert.ok(m.includes(p), `${file} uses ${p}`);
  }
});

test("HUD text is never below 14 px and only uses the shared type tokens", () => {
  for (const file of HUD_FILES) {
    const css = style(read(file));
    for (const [, value] of css.matchAll(/font-size:\s*([^;]+);/g)) {
      const v = value.trim();
      if (v === "inherit") continue;
      assert.match(v, /^var\(--[\w-]+\)$/, `${file}: font-size "${v}" must be a theme token`);
      const px = valuePx(v);
      assert.ok(px !== null, `${file}: ${v} is not a theme.css token`);
      assert.ok(px >= MIN_PX, `${file}: font-size ${v} is ${px}px, under ${MIN_PX}px`);
    }
    assert.doesNotMatch(css, /--hud-fs(-sm)?:/, `${file} must not redefine the HUD type tokens (they live in theme.css)`);
    for (const [, size] of read(file).matchAll(/<LucideIcon[^>]*\ssize=\{(\d+)\}/g)) {
      assert.ok(Number(size) >= MIN_PX, `${file}: a ${size}px icon is under ${MIN_PX}px`);
    }
  }
  assert.ok(tokenPx("--hud-fs-sm") >= MIN_PX, "--hud-fs-sm is at least 14px");
  assert.ok(tokenPx("--hud-fs") >= MIN_PX, "--hud-fs is at least 14px");
});

test("the guide window's body is at the main window's body size", () => {
  const css = style(read("src/lib/GuidePill.svelte"));
  const pill = css.match(/\n {2}\.pill \{([^}]*)\}/)[1];
  assert.match(pill, /font-size:\s*var\(--fs-body\)/);
  const row = css.match(/\n {2}\.row \{([^}]*)\}/)[1];
  assert.match(row, /font-size:\s*var\(--fs-body\)/);
});

test("the eye is never clipped to a circle and no HUD panel hand-rolls the card surface", () => {
  for (const file of ["src/Hud.svelte", "src/lib/GuidePill.svelte", "src/lib/PickPrompt.svelte"]) {
    const css = style(read(file));
    const eye = css.match(/\.eye \{([^}]*)\}/);
    if (eye) assert.doesNotMatch(eye[1], /border-radius/, `${file}: the eye keeps its own square`);
    assert.doesNotMatch(css, /var\(--ui-surface\)|linear-gradient\(180deg, var\(--surface-2\), var\(--surface\)\)/, `${file}: use .x-panel / .x-badge`);
  }
});

test("the guide window measures at its own width and tinted badges stay opaque over the game", () => {
  const guide = style(read("src/lib/GuidePill.svelte"));
  const pill = guide.match(/\.pill \{([^}]*)\}/)[1];
  assert.doesNotMatch(pill, /max-width:[^;]*vw/, "the guide is measured before Rust sizes its window: no width tied to it");
  const hud = style(read("src/Hud.svelte"));
  for (const tone of ["good", "amber"]) {
    assert.match(hud, new RegExp(`\\.tag\\.${tone} \\{\\s*background: linear-gradient\\(var\\(--${tone}-bg\\)[^;]*var\\(--surface\\);`), `.tag.${tone} keeps the --surface underlay`);
  }
});
