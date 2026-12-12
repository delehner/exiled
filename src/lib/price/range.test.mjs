import { test } from "node:test";
import assert from "node:assert/strict";
import { confidenceCells, confidenceOf, rangePos, verdictGain } from "./range.ts";

test("the median sits between min and max, clamped", () => {
  assert.equal(rangePos(3, 2, 4), 50);
  assert.equal(rangePos(2, 2, 4), 0);
  assert.equal(rangePos(9, 2, 4), 100);
  assert.equal(rangePos(1, 2, 4), 0);
  assert.equal(rangePos(3, 3, 3), 50, "one listing");
});

test("confidence grows with the listings", () => {
  assert.equal(confidenceOf(10), "high");
  assert.equal(confidenceOf(5), "medium");
  assert.equal(confidenceOf(1), "low");
  assert.equal(confidenceCells(0), 0);
  assert.equal(confidenceCells(1), 1);
  assert.equal(confidenceCells(8), 4);
  assert.equal(confidenceCells(40), 5);
});

test("the verdict's gain is read from its params", () => {
  assert.equal(verdictGain({ score: "0.42" }), 0.42);
  assert.equal(verdictGain({ slot: "Ring 1" }), null);
  assert.equal(verdictGain({ score: "n/a" }), null);
  assert.equal(verdictGain(null), null);
});
