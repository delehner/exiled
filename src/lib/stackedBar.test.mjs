import { test } from "node:test";
import assert from "node:assert/strict";
import { shares } from "./stackedBar.ts";

test("shares sum to 1 even when the values are tiny", () => {
  const s = shares([
    { id: "a", value: 0.1 },
    { id: "b", value: 0.3 },
  ]);
  assert.equal(s.length, 2);
  assert.ok(Math.abs(s.reduce((n, x) => n + x.fraction, 0) - 1) < 1e-9);
  assert.ok(Math.abs(s[1].fraction - 0.75) < 1e-9);
});

test("shares skip zero, negative and non-finite values", () => {
  const s = shares([
    { id: "a", value: 0 },
    { id: "b", value: -2 },
    { id: "c", value: Number.NaN },
    { id: "d", value: 5 },
  ]);
  assert.deepEqual(s, [{ id: "d", fraction: 1 }]);
});

test("shares of nothing is empty", () => {
  assert.deepEqual(shares([]), []);
});
