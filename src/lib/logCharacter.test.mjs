// `npm test`: the status line about the player's character and the save path (change
// character-from-log). The detected payload is the one the Rust flow test produces
// (crates/log_watcher/tests/character_flow.rs compares it with the same file).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { statusLine, pickCharacter } from "./logCharacter.ts";

const detected = JSON.parse(readFileSync(new URL("./fixtures/log-progress-detected.json", import.meta.url), "utf8"));

const unknown = { ...detected, character: null, class: null, level: null, source: null };
const record = (name, cls, level) => ({ name, class: cls, level, updated_at: 0, slots: [], empty: [] });

test("the detected character shows its name and level, never ?", () => {
  const line = statusLine(detected, []);
  assert.equal(line.name, "Solo_Monk");
  assert.equal(line.level, 16);
  assert.equal(line.class, "Monk");
  assert.equal(line.unknown, false);
  assert.equal(line.guess, false);
  assert.deepEqual(line.known, []);
});

test("a zone guess is marked and still offers the other characters", () => {
  const line = statusLine({ ...detected, source: "last_zone" }, [record("Solo_Monk", "Monk", 16), record("Alt", "Witch", 3)]);
  assert.equal(line.name, "Solo_Monk");
  assert.equal(line.guess, true);
  assert.deepEqual(line.known.map((c) => c.name), ["Alt"]);
});

test("unknown character: the button and the known characters to pick from", () => {
  const line = statusLine(unknown, [record("Solo_Monk", "Monk", 16)]);
  assert.equal(line.name, null);
  assert.equal(line.unknown, true);
  assert.deepEqual(line.known.map((c) => c.name), ["Solo_Monk"]);
});

test("a level-up that may be a party member's is asked about", () => {
  const ask = { name: "Fresh_Druid", class: "Druid", level: 2 };
  assert.deepEqual(statusLine({ ...unknown, confirm: ask }, []).ask, ask);
});

/** A recorder of the backend calls, like App.svelte wires it, and the two answers of the
 * inline confirm of "forget" (ConfirmAction): ✓ runs `forget_character` at once, ✕ runs nothing. */
function setup() {
  const calls = [];
  const invoke = async (cmd, args) => {
    calls.push([cmd, args]);
  };
  const deps = { invoke };
  const forget = async (name, answer) => {
    if (answer === "confirm") await invoke("forget_character", { name });
  };
  return { calls, deps, forget };
}

test("saving a character after a confirmed forget: the forget already ran, the pick saves", async () => {
  const { calls, deps, forget } = setup();
  await forget("Solo_Monk", "confirm");
  await pickCharacter({ name: "Solo_Monk" }, deps);
  assert.deepEqual(calls, [
    ["forget_character", { name: "Solo_Monk" }],
    ["pick_log_character", { name: "Solo_Monk", class: null, level: null }],
  ]);
});

test("saving a character after a cancelled forget: nothing was forgotten", async () => {
  const { calls, deps, forget } = setup();
  await forget("Solo_Monk", "cancel");
  await pickCharacter({ name: "Solo_Monk" }, deps);
  assert.deepEqual(calls, [["pick_log_character", { name: "Solo_Monk", class: null, level: null }]]);
});

test("a typed character is saved with its class and level", async () => {
  const { calls, deps } = setup();
  await pickCharacter({ name: " Typed_Name ", class: " Witch ", level: 12 }, deps);
  assert.deepEqual(calls, [["pick_log_character", { name: "Typed_Name", class: "Witch", level: 12 }]]);
  await assert.rejects(pickCharacter({ name: "  " }, deps));
});
