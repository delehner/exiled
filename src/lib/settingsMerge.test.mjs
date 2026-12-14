// `npm test`: a screen's save keeps what another screen saved meanwhile (settingsMerge.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mergeChanges } from "./settingsMerge.ts";

test("a stale copy never puts back the old inventory key", () => {
  const base = { inventory_key: "I", wealth_add_stacks: false, hotkeys: { price_check: "F2", toggle_overlay: "F3" } };
  const current = { ...base, inventory_key: "B" };
  const next = { ...base, wealth_add_stacks: true };
  assert.deepEqual(mergeChanges(current, base, next), { ...current, wealth_add_stacks: true });
});

test("nested objects merge key by key", () => {
  const base = { hotkeys: { price_check: "F2", toggle_overlay: "F3" } };
  const current = { hotkeys: { price_check: "F2", toggle_overlay: "F9" } };
  const next = { hotkeys: { price_check: "F5", toggle_overlay: "F3" } };
  assert.deepEqual(mergeChanges(current, base, next), { hotkeys: { price_check: "F5", toggle_overlay: "F9" } });
});

test("no change keeps the saved settings, a changed field wins", () => {
  const current = { a: 1, b: [1] };
  assert.equal(mergeChanges(current, { a: 0, b: [1] }, { a: 0, b: [1] }), current);
  assert.deepEqual(mergeChanges(current, { a: 0, b: [1] }, { a: 0, b: [2] }), { a: 1, b: [2] });
  assert.deepEqual(mergeChanges(current, { a: 0, c: null }, { a: 0, c: "x" }), { a: 1, b: [1], c: "x" });
});

test("a screen's save keeps the calibration and every field it did not change", () => {
  // The screen loaded the settings before the player calibrated at 2560x1440 and changed
  // the inventory key, the guide window and the units elsewhere.
  const base = {
    inventory_key: "I",
    inventory_calibration: [],
    hotkeys: { price_check: "F2", gear_values: "F10" },
    guide_window: { layout: "horizontal", horizontal: null },
    currency_units: { default_unit: "Exalted Orb", views: {} },
    defaults_version: 1,
    show_gear_values: true,
    wealth_add_stacks: false,
  };
  const current = {
    ...base,
    inventory_key: "B",
    inventory_calibration: [{ client_width: 2560, client_height: 1440, first: [1730, 780], last: [2500, 1100] }],
    guide_window: { layout: "vertical", horizontal: { x: 0.5, y: 0.1 } },
    currency_units: { default_unit: "Divine Orb", views: { wealth: "Exalted Orb" } },
    show_gear_values: false,
  };
  const next = { ...base, wealth_add_stacks: true };
  assert.deepEqual(mergeChanges(current, base, next), { ...current, wealth_add_stacks: true });
  // A save with no change at all hands back the saved settings untouched.
  assert.equal(mergeChanges(current, base, structuredClone(base)), current);
});
