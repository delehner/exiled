import { test } from "node:test";
import assert from "node:assert/strict";
import { changeOver, currencySlices, donutArcs } from "./summary.ts";

const DAY = 86400;
const snap = (day, currency, counts = {}) => ({ at: day * DAY, currency, counts, unit: "Exalted Orb", gear: 0 });

test("the 7-day change compares with the snapshot a week before, else the oldest", () => {
  const v = (s) => s.currency;
  assert.equal(changeOver([snap(0, 10)], v), null);
  assert.equal(changeOver([snap(0, 10), snap(2, 15), snap(4, 30)], v), 20, "younger than a week: from the oldest");
  assert.equal(changeOver([snap(0, 10), snap(3, 15), snap(12, 30)], v), 15, "the newest one at least 7 days old");
  assert.equal(changeOver([snap(0, 10), snap(4, 30)], () => null), null);
});

test("the currency splits by today's prices and adds up to the snapshot's total", () => {
  const rates = { "Divine Orb": 260, "Exalted Orb": 1 };
  const s = snap(0, 1240, { "Divine Orb": 4, "Exalted Orb": 200, "Chaos Orb": 0 });
  const parts = currencySlices(s, (n) => rates[n] ?? null);
  assert.deepEqual(parts.map((p) => p.name), ["Divine Orb", "Exalted Orb"], "only what is held, biggest first");
  assert.ok(Math.abs(parts.reduce((a, p) => a + p.value, 0) - 1240) < 1e-9);
  assert.equal(currencySlices(snap(0, 5, { "Mirror of Kalandra": 1 }), () => null), null, "a held currency without a price");
  assert.deepEqual(currencySlices(snap(0, 0), () => 1), []);
});

test("the donut's arcs follow each other around the circle", () => {
  const arcs = donutArcs([3, 1, 0, -2]);
  assert.deepEqual(arcs.map((a) => a.length), [75, 25, 0, 0]);
  assert.deepEqual(arcs.map((a) => a.offset), [-0, -75, -100, -100]);
  assert.deepEqual(donutArcs([0]).map((a) => a.length), [0]);
});
