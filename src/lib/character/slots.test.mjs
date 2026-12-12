// `npm test`: the Personagem tab's slot icons and next upgrade (change overlay-ia-personagem-hub).
import { test } from "node:test";
import assert from "node:assert/strict";
import { CORE_SLOTS, nextUpgrade, slotIcon, upgradeKind } from "./slots.ts";
import { LUCIDE } from "../ui/lucide.ts";

const sug = (slot, score, perDiv, kind = "buy") => ({
  comparison: { slot, score, deltas: [] },
  source: kind === "craft" ? { kind, plan: {} } : { kind, tier: "budget", price: {} },
  cost: 1,
  gain_per_divine: perDiv,
});

test("every core slot has a Lucide icon that exists", () => {
  assert.equal(CORE_SLOTS.length, 10);
  for (const s of CORE_SLOTS) assert.ok(slotIcon(s) in LUCIDE, s);
  assert.equal(slotIcon("Weapon 1 Swap"), "bow-arrow");
  assert.equal(slotIcon("Flask 1"), "plus");
});

test("the next upgrade is the plan's first step", () => {
  const first = sug("Gloves", 0.9, 7);
  const report = { suggestions: [sug("Helmet", 2, 9)], expected: { steps: [{ suggestion: first, marginal_gain: 0.9, cumulative_cost: 1, guide: [] }] }, conservative: null, notes: [] };
  assert.equal(nextUpgrade(report).suggestion.comparison.slot, "Gloves");
  assert.equal(nextUpgrade(report).gain, 0.9);
});

test("without a plan, the best positive suggestion by gain per divine", () => {
  const report = { suggestions: [sug("Helmet", 2, 1), sug("Boots", 1, 5, "craft"), sug("Belt", -1, 9)], expected: null, conservative: null, notes: [] };
  const next = nextUpgrade(report);
  assert.equal(next.suggestion.comparison.slot, "Boots");
  assert.equal(upgradeKind(next.suggestion), "craft");
  assert.equal(nextUpgrade({ suggestions: [sug("Belt", -1, 9)], expected: null, conservative: null, notes: [] }), null);
  assert.equal(nextUpgrade(null), null);
});
