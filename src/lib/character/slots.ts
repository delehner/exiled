// The Personagem tab's slot helpers (change overlay-ia-personagem-hub): the Lucide icon of each
// equipment slot (mockups v2: no game art for slots) and the next upgrade of a report. Pure, so
// `npm test` covers it (slots.test.mjs).
import type { LucideName } from "../ui/lucide";
import type { UpgradeReport, UpgradeSuggestion } from "../domain";

/** The ten core slots, in the inventory's layout order (rows, left to right). */
export const CORE_SLOTS = [
  "Weapon 1",
  "Helmet",
  "Weapon 2",
  "Body Armour",
  "Ring 1",
  "Amulet",
  "Ring 2",
  "Gloves",
  "Belt",
  "Boots",
] as const;

const ICONS: Record<string, LucideName> = {
  "Weapon 1": "bow-arrow",
  "Weapon 2": "shield",
  Helmet: "crown",
  "Body Armour": "shirt",
  Amulet: "gem",
  "Ring 1": "circle-dot",
  "Ring 2": "circle-dot",
  Gloves: "hand",
  Belt: "minus",
  Boots: "footprints",
};

/** The slot's icon; swaps share their slot's, anything else (flasks, charms) gets `plus`. */
export function slotIcon(slot: string): LucideName {
  return ICONS[slot] ?? ICONS[slot.replace(/ Swap$/, "")] ?? "plus";
}

/** Whether a suggestion is bought or crafted ("checked": the item the player price-checked, bought). */
export function upgradeKind(s: UpgradeSuggestion): "buy" | "craft" {
  return s.source.kind === "craft" ? "craft" : "buy";
}

/**
 * The next upgrade: the first step of the expected plan (the order to invest), else the best
 * positive suggestion by gain per divine; null when nothing improves the build.
 */
export function nextUpgrade(report: UpgradeReport | null | undefined): { suggestion: UpgradeSuggestion; gain: number } | null {
  const step = report?.expected?.steps[0];
  if (step) return { suggestion: step.suggestion, gain: step.marginal_gain };
  const best = (report?.suggestions ?? [])
    .filter((s) => s.comparison.score > 0)
    .sort((a, b) => (b.gain_per_divine ?? 0) - (a.gain_per_divine ?? 0) || b.comparison.score - a.comparison.score)[0];
  return best ? { suggestion: best, gain: best.comparison.score } : null;
}
