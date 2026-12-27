// `npm test`: more static guards for the 1.0.2 package's fixes in the Windows shell
// (`src-tauri/`), which Linux CI cannot build (the src-tauri tests run on Windows CI).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (f) => readFileSync(new URL(`../${f}`, import.meta.url), "utf8");
const fnBody = (src, sig) => {
  const at = src.indexOf(sig);
  assert.ok(at >= 0, `${sig} not found`);
  return src.slice(at, src.indexOf("\n}\n", at));
};

// R-INV-003 (QA B19): a bag item's icon ends with its badge however the badge goes (its fade,
// a click on it that opens the overlay, the overlay opening).
test("hiding the badge forgets the bag before drawing the icons again", () => {
  const hide = fnBody(read("src-tauri/src/hud.rs"), "pub fn hide(app: &AppHandle, surface: Surface) {");
  const badge = hide.slice(hide.indexOf("if surface == Surface::Badge {"));
  const drop = badge.indexOf("crate::inventory::drop_bag(app);");
  const redraw = badge.indexOf("crate::inventory::redraw(app);");
  assert.ok(drop >= 0 && drop < redraw, "drop_bag runs before redraw");
});

// R-INV-012: an equipped press is saved as gear only through the panel gate.
test("price_check gates the gear save by the panel", () => {
  const check = fnBody(read("src-tauri/src/lib.rs"), "fn price_check(app: &AppHandle) {");
  const gate = check.indexOf("inventory::gear_place(");
  const save = check.indexOf("state.gear.save_pressed(");
  assert.ok(gate >= 0 && gate < save, "gear_place runs before save_pressed");
  const inv = fnBody(read("src-tauri/src/inventory.rs"), "pub fn gear_place(");
  // Only a tracked panel (inventory icons on, a key watched) gates; untracked, it always saves.
  assert.match(inv, /\.is_none_or\(\|inv\| !inv\.watching\.load\(Ordering::SeqCst\) \|\| lock\(&inv\.panel\)\.is_open\(\)\)/);
  assert.match(inv, /geo::gear_place\(/);
});

// QA B16: a second pump asking the same question keeps it and logs nothing new.
test("the character question is logged once per login", () => {
  const src = read("src-tauri/src/character_prompt.rs");
  assert.match(src, /let already = hud::asks\(app, prompt\.id\);/);
  assert.match(src, /if !already \{\s*log::info!\("character: asked in game which character plays"\);/);
});

// R-WIN-001 (exception authorized 2026-12-14): opening the overlay hides exactly the windows
// that give way to it (the F2 badge, the guide and the question, `domain::hud_windows`), never
// the toasts or the inventory icons.
test("opening the overlay hides only the windows that give way to it", () => {
  const opened = fnBody(read("src-tauri/src/hud.rs"), "pub fn overlay_opened(app: &AppHandle) {");
  assert.match(opened, /if !surface\.rules\(\)\.gives_way_to_overlay\(\) \{\s*continue;\s*\}/);
  const rules = read("crates/domain/src/hud_windows.rs");
  assert.match(rules, /matches!\(self, HudWindow::Badge \| HudWindow::Guide \| HudWindow::Pick\)/);
  assert.match(read("src-tauri/src/overlay.rs"), /hud::overlay_opened\(/);
});
