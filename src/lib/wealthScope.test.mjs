// `npm test`: Wealth's "Liga" and "Personagem" views (change character-profiles).
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadScope, saveScope, scopedSnapshots } from "./wealthScope.ts";

const snap = (at, characters) => ({
  at,
  league: "Rise",
  unit: "Exalted Orb",
  divine_price: 200,
  counts: { "Divine Orb": 1 },
  currency: 200,
  unpriced: [],
  gear: 70,
  gear_missing: 0,
  gear_priced_at: null,
  gear_source: "equipped",
  ...(characters ? { characters } : {}),
});

const snaps = [snap(1), snap(2, { Fenrir: 50, Lyra: 20 }), snap(3, { Lyra: 30 })];

test("the league view keeps the stash and every character's gear", () => {
  assert.deepEqual(scopedSnapshots(snaps, "league", "Fenrir"), snaps);
  assert.deepEqual(scopedSnapshots(snaps, "league", null), snaps);
});

test("the character view shows only the active profile's own gear", () => {
  const fenrir = scopedSnapshots(snaps, "character", "Fenrir");
  assert.deepEqual(
    fenrir.map((s) => [s.at, s.gear, s.currency]),
    [[2, 50, 0]],
  );
  // Never another profile's value, nor the league sum, nor the shared stash.
  for (const s of fenrir) {
    assert.deepEqual(Object.keys(s.characters), ["Fenrir"]);
    assert.deepEqual(s.counts, {});
  }
  assert.deepEqual(
    scopedSnapshots(snaps, "character", "Lyra").map((s) => s.gear),
    [20, 30],
  );
});

test("the character view is empty in the neutral state or for an unknown character", () => {
  assert.deepEqual(scopedSnapshots(snaps, "character", null), []);
  assert.deepEqual(scopedSnapshots(snaps, "character", ""), []);
  assert.deepEqual(scopedSnapshots(snaps, "character", "Someone"), []);
});

test("the chosen view is remembered", () => {
  const mem = new Map();
  const store = { getItem: (k) => mem.get(k) ?? null, setItem: (k, v) => mem.set(k, v) };
  assert.equal(loadScope(store), "league");
  saveScope("character", store);
  assert.equal(loadScope(store), "character");
  saveScope("league", store);
  assert.equal(loadScope(store), "league");
  mem.set("exiled.wealth.scope", "junk");
  assert.equal(loadScope(store), "league");
  assert.equal(loadScope(null), "league");
});
