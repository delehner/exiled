// "Precificar" in Guia › Níveis da build never crashes on a missing quote (chunk C).
import { test } from "node:test";
import assert from "node:assert/strict";
import { gearPriceOf } from "./gearPrice.ts";

test("a quote with a value is priced", () => {
  const quote = { value: 2.5, unit: "Divine Orb", volume: 4 };
  assert.deepEqual(gearPriceOf(quote), { state: "priced", quote });
});

test("null, missing or broken answers are 'no price'", () => {
  for (const answer of [null, undefined, {}, { value: null }, { value: "3" }, { value: NaN }, { value: Infinity }, 7, "x"]) {
    assert.deepEqual(gearPriceOf(answer), { state: "none" }, JSON.stringify(answer));
  }
});
