// QA S5: the guide window and the "Which character?" question start at a size that holds them.
// Each window is sized to its page's drawn size once the page reports it (hud_guide_fit,
// hud_pick_fit); a window shown before that (GUIDE_SHOW_ANYWAY) has its start size, which was
// narrower than the redesigned pill and question (change hud-main-design), so they were cut.
// The start sizes in src-tauri/src/hud.rs must be at least the widths the CSS fixes, and the
// largest size Rust accepts at least the start.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (f) => readFileSync(join(root, f), "utf8");
const hudRs = read("src-tauri/src/hud.rs");
const size = (name) => {
  const m = hudRs.match(new RegExp(`const ${name}: \\(f64, f64\\) = \\(([\\d.]+), ([\\w.:]+)\\);`));
  assert.ok(m, name);
  return [Number(m[1]), Number(m[2])];
};
const cssPx = (file, selector, prop) => {
  const src = read(file);
  const css = src.slice(src.indexOf("<style>"));
  const block = css.match(new RegExp(`\\n  ${selector.replace(/[.]/g, "\\.")} \\{([^}]*)\\}`));
  assert.ok(block, `${file} ${selector}`);
  const m = block[1].match(new RegExp(`(?:^|\\n)\\s*${prop}:\\s*([\\d.]+)px`));
  assert.ok(m, `${file} ${selector} ${prop}`);
  return Number(m[1]);
};

test("the question starts as wide as it is drawn", () => {
  const [w, h] = size("PICK_SIZE");
  const [mw, mh] = size("PICK_MAX");
  assert.ok(w >= cssPx("src/lib/PickPrompt.svelte", ".ask", "width"), `PICK_SIZE ${w}`);
  assert.ok(h >= 271, "271-277 px tall in every language at 1080p");
  assert.ok(mw >= w && mh >= h);
});

test("the guide pill and panel start at least as wide as their CSS", () => {
  const [w, h] = size("GUIDE_SIZE");
  assert.ok(w >= cssPx("src/lib/GuidePill.svelte", ".pill", "min-width"), `GUIDE_SIZE ${w}`);
  assert.ok(h >= 85, "the shortest drawn pill is 85 px tall at 1080p");
  const [pw] = size("PANEL_SIZE");
  assert.ok(pw >= cssPx("src/lib/GuidePill.svelte", ".pill.vertical", "width"), `PANEL_SIZE ${pw}`);
});
