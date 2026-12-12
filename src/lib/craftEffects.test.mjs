// `npm test`: the pure helpers behind the rune-effect chips of the Craft view.
import { test } from "node:test";
import assert from "node:assert/strict";
import { addEffect, effectMessage } from "./craftEffects.ts";

test("every effect has a chip text with its values", () => {
  assert.deepEqual(effectMessage({ kind: "affix_allowed", side: "suffix", delta: 1 }), { key: "craft.effect.suffix", values: { delta: "+1" } });
  assert.deepEqual(effectMessage({ kind: "affix_allowed", side: "prefix", delta: -1 }), { key: "craft.effect.prefix", values: { delta: "-1" } });
  assert.deepEqual(effectMessage({ kind: "can_roll", family: "Marksman" }), { key: "craft.effect.canRoll", values: { family: "Marksman" } });
});

test("adding the same kind of effect again adds up or is ignored", () => {
  const one = [{ kind: "affix_allowed", side: "suffix", delta: 1 }];
  assert.deepEqual(addEffect(one, { kind: "affix_allowed", side: "suffix", delta: 1 }), [{ kind: "affix_allowed", side: "suffix", delta: 2 }]);
  assert.deepEqual(addEffect(one, { kind: "affix_allowed", side: "suffix", delta: -1 }), []);
  assert.equal(addEffect(one, { kind: "affix_allowed", side: "prefix", delta: 1 }).length, 2);
  const fam = [{ kind: "can_roll", family: "Marksman" }];
  assert.equal(addEffect(fam, { kind: "can_roll", family: "Marksman" }).length, 1);
});
