import { test } from "node:test";
import assert from "node:assert/strict";
import { loadRecent, pushRecent, recentKey, recentOf, saveRecent, RECENT_KEPT, RECENT_SHOWN } from "./recent.ts";

const check = (name, value = 1, lines = ["+80 to maximum Life"]) => ({
  status: "priced",
  item: { item_class: "Rings", rarity: "rare", name, base_type: "Sapphire Ring", item_level: 81, corrupted: false, unidentified: false, stack_size: null, modifiers: [{ kind: "explicit", tier: 1, lines: lines.map((text) => ({ text })) }], language: "en" },
  quote: { source: "trade", value, unit: "Divine Orb", league: "Standard", low: 1, high: 2, volume: 10 },
});

const memory = () => {
  const m = new Map();
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, v) };
};

test("the same item checked again moves to the top instead of repeating", () => {
  let list = pushRecent([], check("Storm Loop", 3), null, 1);
  list = pushRecent(list, check("Wanderlust", 2), null, 2);
  list = pushRecent(list, check("Storm Loop", 3.5), null, 3);
  assert.deepEqual(list.map((i) => i.check.item.name), ["Storm Loop", "Wanderlust"]);
  assert.equal(list[0].check.quote.value, 3.5, "the newer price is kept");
});

test("another copy with other mods is another entry", () => {
  assert.notEqual(recentKey(check("Storm Loop", 1, ["a"])), recentKey(check("Storm Loop", 1, ["b"])));
});

test("only the selected league's items are shown, newest first and capped", () => {
  let list = [];
  for (let i = 0; i < 12; i++) list = pushRecent(list, check(`Item ${i}`), i % 2 ? "Standard" : null, i);
  assert.equal(list.length, Math.min(12, RECENT_KEPT));
  const auto = recentOf(list, null);
  assert.ok(auto.every((i) => i.league === ""));
  assert.equal(auto[0].check.item.name, "Item 10");
  assert.ok(recentOf(list, " standard ").every((i) => i.league === "standard"));
  for (let i = 0; i < 40; i++) list = pushRecent(list, check(`More ${i}`), null, 100 + i);
  assert.equal(list.length, RECENT_KEPT);
  assert.equal(recentOf(list, null).length, RECENT_SHOWN);
});

test("the list survives a restart and bad entries are dropped", () => {
  const store = memory();
  saveRecent(pushRecent([], check("Storm Loop"), null, 1), store);
  assert.equal(loadRecent(store)[0].check.item.name, "Storm Loop");
  store.setItem("exiled.price.recent", JSON.stringify([{ key: "x" }, ...JSON.parse(store.getItem("exiled.price.recent"))]));
  assert.equal(loadRecent(store).length, 1);
  store.setItem("exiled.price.recent", "{not json");
  assert.deepEqual(loadRecent(store), []);
  assert.deepEqual(loadRecent(null), []);
});
