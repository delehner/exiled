// `npm test`: the pure helpers behind the craft flow diagram.
import { test } from "node:test";
import assert from "node:assert/strict";
import { rows, spread } from "./craftFlow.ts";

const step = (id, depth, otherwise, method) => ({ id, depth, otherwise, kind: "use", method, effects: [] });

test("branches: the else side and what is under it are off the happy path", () => {
  const flow = [step(0, 0, false, "A"), step(1, 0, false, null), step(2, 1, false, "B"), step(3, 1, true, "C"), step(4, 2, false, "D"), step(5, 0, false, "E")];
  const r = rows(flow);
  assert.deepEqual(
    r.map((x) => x.miss),
    [false, false, false, true, true, false],
  );
  assert.deepEqual(
    r.map((x) => x.branch),
    [null, null, "then", "otherwise", "then", null],
  );
  assert.deepEqual(
    r.map((x) => x.number),
    [1, 0, 2, 3, 4, 5],
  );
});

test("spread: a histogram of the percentiles, the tallest bar is 1", () => {
  const q = Array.from({ length: 19 }, (_, i) => (i + 1) * 10);
  const s = spread(q, [95]);
  assert.equal(s.bars.length, 16);
  assert.equal(Math.max(...s.bars.map((b) => b.h)), 1);
  assert.equal(s.at(10), 0);
  assert.equal(s.at(190), 1);
  assert.equal(s.at(null), null);
});

test("spread: equal percentiles are one jump, the mass is not lost", () => {
  const q = [5, 5, 5, 5, 5, 5, 5, 5, 5, 20, 20, 20, 20, 20, 20, 20, 20, 20, 90];
  const s = spread(q, []);
  assert.ok(s.bars.every((b) => b.h >= 0 && b.h <= 1));
  assert.equal(s.bars[0].h, 1);
});

test("spread: nothing to draw without two values", () => {
  assert.equal(spread([], [3]), null);
});

test("spread: no percentiles means no bars, only the markers' axis", () => {
  const s = spread([], [10, 20]);
  assert.deepEqual(s.bars, []);
  assert.equal(s.at(10), 0);
  assert.equal(s.at(20), 1);
});

test("spread: a single percentile draws nothing and does not crash", () => {
  const s = spread([5], [5, 9]);
  assert.deepEqual(s.bars, []);
});

test("spread: a certain cost (every percentile equal) is one full bar", () => {
  const s = spread(Array(19).fill(40), []);
  assert.equal(s.bars.filter((b) => b.h > 0).length, 1);
  assert.equal(Math.max(...s.bars.map((b) => b.h)), 1);
});

test("spread: a mean far above the 95th percentile squeezes the bars to the left", () => {
  const q = Array.from({ length: 19 }, (_, i) => (i + 1) * 10);
  const s = spread(q, [5000]);
  assert.equal(s.at(5000), 1);
  assert.ok(s.bars.slice(4).every((b) => b.h === 0), "no mass beyond the 95th percentile");
  assert.ok(s.bars.every((b) => b.h >= 0 && b.h <= 1));
});
