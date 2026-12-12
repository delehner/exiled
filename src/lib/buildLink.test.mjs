// `npm test`: the overlay side of builds per character (change build-per-character).
import { test } from "node:test";
import assert from "node:assert/strict";
import { characterSwitch, sortOffers } from "./buildLink.ts";

test("the first reading never prompts", () => {
  assert.deepEqual(characterSwitch(undefined, "Old_Char", true), { seen: "Old_Char", prompt: false });
  assert.deepEqual(characterSwitch(undefined, "New_Char", false), { seen: "New_Char", prompt: null });
});

test("a new character without a build prompts to import or pick one", () => {
  assert.deepEqual(characterSwitch("Old_Char", "New_Char", false), { seen: "New_Char", prompt: true });
});

test("switching back to a character with a build hides the prompt", () => {
  assert.deepEqual(characterSwitch("New_Char", "Old_Char", true), { seen: "Old_Char", prompt: false });
});

test("the same character, or none, leaves the prompt alone", () => {
  assert.deepEqual(characterSwitch("New_Char", "New_Char", false), { seen: "New_Char", prompt: null });
  assert.deepEqual(characterSwitch("New_Char", null, false), { seen: null, prompt: null });
});

test("the migrated (unlinked) build is offered first, then the newest", () => {
  const o = (id, saved_at, unlinked) => ({ id, label: null, saved_at, characters: [], unlinked });
  assert.deepEqual(sortOffers([o(1, 10, false), o(2, 1, true), o(3, 20, false)]).map((x) => x.id), [2, 3, 1]);
});
