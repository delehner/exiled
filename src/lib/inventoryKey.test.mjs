import { test } from "node:test";
import assert from "node:assert/strict";
import { inventoryKeyOf } from "./inventoryKey.ts";

test("letters are accepted, upper case", () => {
  assert.equal(inventoryKeyOf({ key: "b", code: "KeyB" }), "B");
  assert.equal(inventoryKeyOf({ key: "B", code: "KeyB" }), "B");
  // AZERTY: the key at QWERTY's Q types A.
  assert.equal(inventoryKeyOf({ key: "a", code: "KeyQ" }), "A");
  // A non-Latin layout: the physical key.
  assert.equal(inventoryKeyOf({ key: "и", code: "KeyB" }), "B");
});

test("digits, F1 to F12 and Tab", () => {
  assert.equal(inventoryKeyOf({ key: "7", code: "Digit7" }), "7");
  assert.equal(inventoryKeyOf({ key: "&", code: "Digit1" }), "1");
  assert.equal(inventoryKeyOf({ key: "F5", code: "F5" }), "F5");
  assert.equal(inventoryKeyOf({ key: "F12", code: "F12" }), "F12");
  assert.equal(inventoryKeyOf({ key: "Tab", code: "Tab" }), "Tab");
});

test("other keys and combinations are refused", () => {
  for (const e of [
    { key: "Escape", code: "Escape" },
    { key: "Shift", code: "ShiftLeft" },
    { key: "F13", code: "F13" },
    { key: " ", code: "Space" },
    { key: "Enter", code: "Enter" },
    { key: "b", code: "KeyB", ctrlKey: true },
    { key: "b", code: "KeyB", altKey: true },
  ]) {
    assert.equal(inventoryKeyOf(e), null, JSON.stringify(e));
  }
});
