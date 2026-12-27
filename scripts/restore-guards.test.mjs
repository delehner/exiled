// Static guard for R-INV-013 (the equipped items come back after a restart): the wiring lives
// in the Windows shell, which Linux CI cannot run.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { ROOT } from "./check-rules.mjs";

const read = (f) => readFileSync(join(ROOT, f), "utf8");

test("guard: the icons draw the saved equipment back once per character and run", () => {
  const text = read("src-tauri/src/inventory.rs");
  const draw = text.slice(text.indexOf("fn draw(app: &AppHandle)"), text.indexOf("fn hide_unless_shown_by_panel"));
  // Before the icons are collected, the saved gear is put back into the remembered items.
  const restore = draw.indexOf("restore_saved_gear(app, &inv, &state);");
  assert.ok(restore > 0, "draw() restores the saved gear");
  assert.ok(restore < draw.indexOf("remembered_icons("), "and does it before drawing");
  // From the active character's saved items, never from a search.
  const body = text.slice(text.indexOf("fn restore_saved_gear("), text.indexOf("fn hide_unless_shown_by_panel"));
  assert.match(body, /state\.gear\.equipped_items\(\)/);
  assert.match(body, /geo::restore_equipped\(/);
  assert.doesNotMatch(body, /price_rare|price_check|\.quote\(/, "nothing is searched");
  // Once per (league, character) and run: Clear stays cleared; a game exit starts a new run.
  assert.match(body, /lock\(&inv\.restored\)\.insert\(key\.clone\(\)\)/);
  const exited = text.slice(text.indexOf("pub fn exited("), text.indexOf("pub(crate) struct KeyDown"));
  assert.match(exited, /lock\(&inv\.restored\)\.clear\(\)/);
  const clear = text.slice(text.indexOf("pub fn inventory_clear("), text.indexOf("pub fn inventory_open("));
  assert.doesNotMatch(clear, /restored/);
});
