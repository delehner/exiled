// `npm test`: the status line about the player's character and the save path (change
// character-from-log). The detected payload is the one the Rust flow test produces
// (crates/log_watcher/tests/character_flow.rs compares it with the same file).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { statusLine, pickCharacter, pickerOptions, activeProfile, activeSource, chooserModel } from "./logCharacter.ts";

const detected = JSON.parse(readFileSync(new URL("./fixtures/log-progress-detected.json", import.meta.url), "utf8"));

const unknown = { ...detected, character: null, class: null, level: null, source: null };
const record = (name, cls, level) => ({ name, class: cls, level, league: "Dawn", has_build: false, updated_at: 0, slots: [], empty: [] });
const info = (active, characters, unplaced = []) => ({ active, characters, unplaced, league: "Dawn", unsure: false, session: null, log_character: null, log_class: null, has_code: false, now: 0 });
const kinds = (opts) => opts.map((o) => (o.kind === "new" || o.kind === "none" ? o.kind : `${o.kind}:${o.character?.name ?? o.name}`));

test("the detected character shows its name and level", () => {
  const line = statusLine(detected);
  assert.equal(line.name, "Solo_Monk");
  assert.equal(line.level, 16);
  assert.equal(line.class, "Monk");
  assert.equal(line.unknown, false);
  assert.equal(line.unsure, false);
});

test("after a login nothing of the old character is shown", () => {
  const line = statusLine({ ...unknown, class: "Monk", level: 16, unsure: true, suggestion: "Solo_Monk" });
  assert.equal(line.name, null);
  assert.equal(line.unsure, true);
  assert.equal(line.class, null);
  assert.equal(line.level, null);
});

test("a level-up that may be a party member's is asked about", () => {
  const ask = { name: "Fresh_Druid", class: "Druid", level: 2 };
  assert.deepEqual(statusLine({ ...unknown, confirm: ask }).ask, ask);
});

test("picker: suggestion first, then the question, the league, the league-less, new, none", () => {
  const p = { ...unknown, unsure: true, suggestion: "B", confirm: { name: "Fresh", class: "Druid", level: 2 } };
  const opts = pickerOptions(p, info("A", [record("A", "Monk", 9), record("B", "Witch", 50), record("C", "Huntress", 3)], [record("Old", "Ranger", 70)]));
  assert.deepEqual(kinds(opts), ["suggested:B", "ask:Fresh", "known:C", "unplaced:Old", "new", "none"]);
});

test("picker: never offers the active one, never a name twice", () => {
  const opts = pickerOptions({ ...unknown, suggestion: "A" }, info("A", [record("A", "Monk", 9)], [record("A", "Monk", 9)]));
  assert.deepEqual(kinds(opts), ["new", "none"]);
});

test("picker: a fresh start puts new first; no one active, no none", () => {
  const opts = pickerOptions({ ...unknown, unsure: true, hint: "fresh_start" }, info(null, [record("A", "Monk", 9)]));
  assert.deepEqual(kinds(opts), ["new", "known:A"]);
});

test("picker works with the log off", () => {
  assert.deepEqual(kinds(pickerOptions(null, info(null, [record("A", "Monk", 9)]))), ["known:A", "new"]);
  assert.deepEqual(kinds(pickerOptions(null, null)), ["new"]);
});

test("the active profile is the league's record of the active name", () => {
  assert.equal(activeProfile(info("A", [record("A", "Monk", 9)]))?.name, "A");
  assert.equal(activeProfile(info(null, [record("A", "Monk", 9)])), null);
  assert.equal(activeProfile(null), null);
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

test("the Character tab says whether the log proved the active character or the player picked it", () => {
  const info = { active: "Fenrir", characters: [] };
  const p = (over) => ({ character: "Fenrir", class: "Deadeye", level: 90, area: null, area_level: null, switches: 1, manual: false, source: "level_up", confirm: null, ...over });
  assert.equal(activeSource(p({}), info), "log");
  assert.equal(activeSource(p({ source: "death" }), info), "log");
  assert.equal(activeSource(p({ source: "confirmed" }), info), "log");
  assert.equal(activeSource(p({ source: "picked" }), info), "hand");
  // Re-confirmed by the login's first zone (change auto-reconfirm-character): provisional.
  assert.equal(activeSource(p({ source: "zone" }), info), "zone");
  assert.equal(activeSource(p({ source: "zone", unsure: true }), info), "hand");
  // The log names someone else, or proved nobody since a login: the pick is the player's.
  assert.equal(activeSource(p({ character: "Lyra" }), info), "hand");
  assert.equal(activeSource(p({ unsure: true }), info), "hand");
  assert.equal(activeSource(null, info), "hand");
  // Neutral state: no card at all.
  assert.equal(activeSource(p({}), { active: null, characters: [] }), null);
});

test("the chooser puts the character the log names first, as a known profile", () => {
  const fen = record("Fenrir", "Deadeye", 87);
  const lyra = record("Lyra", "Invoker", 64);
  const m = chooserModel(null, { ...info(null, [lyra, fen]), log_character: { name: "Fenrir", class: "Deadeye" } });
  assert.equal(m.hero?.kind, "known");
  assert.equal(m.hero.character.name, "Fenrir");
  assert.equal(m.hero.inGame, true);
  assert.deepEqual(m.others.map((o) => o.character.name), ["Lyra"]);
});

test("the chooser offers a character the log names without a profile", () => {
  const m = chooserModel({ ...unknown, character: "Nova", class: "Monk", level: 3 }, info(null, []));
  assert.deepEqual(m.hero, { kind: "new", name: "Nova", class: "Monk", level: 3 });
});

test("the chooser's pending question wins and archived profiles are hidden", () => {
  const fen = record("Fenrir", "Deadeye", 87);
  const old = record("Old", "Witch", 90);
  const m = chooserModel({ ...unknown, confirm: { name: "Kai", class: "Monk", level: 9 } }, info(null, [fen], [old]), new Set(["Fenrir"]));
  assert.equal(m.hero?.kind, "ask");
  assert.deepEqual(m.others.map((o) => [o.character.name, o.unplaced]), [["Old", true]]);
});

test("the chooser falls back to the suggestion, not in game, and nothing while unsure", () => {
  const fen = record("Fenrir", "Deadeye", 87);
  const m = chooserModel({ ...unknown, unsure: true, character: "Ghost", suggestion: "Fenrir" }, info(null, [fen]));
  assert.equal(m.hero?.kind, "known");
  assert.equal(m.hero.inGame, false);
  assert.equal(chooserModel(null, info(null, [fen])).hero, null);
});
