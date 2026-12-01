import type { CraftTarget, ItemEffect, PoolMod, StatOrigin, StatTarget } from "./domain";

/** One mod of the custom target, with what the pool says about it. */
export interface CustomStat {
  template: string;
  group: string;
  affix: "prefix" | "suffix";
  /** Worst acceptable tier (1 = best); null = any tier. */
  tier: number | null;
  tiers: number;
  bestTier: number;
  origin: StatOrigin;
  /** Only desecration gives it, so it is always planned as desecrated. */
  desecratedOnly: boolean;
}

/**
 * The item the player builds by hand in the Craft tab. Kept in memory while the app runs, so
 * leaving the tab (or a plan) and coming back finds the item as it was; not persisted.
 */
export const custom = $state<{
  itemClass: string;
  base: string;
  level: number;
  stats: CustomStat[];
  /** Runes and soul cores socketed in the base: their effects are fixed on the item. */
  effects: ItemEffect[];
}>({ itemClass: "", base: "", level: 82, stats: [], effects: [] });

export function statOf(m: PoolMod): CustomStat {
  return {
    template: m.template,
    group: m.group,
    affix: m.affix,
    tier: null,
    tiers: m.tiers,
    bestTier: m.best_tier,
    origin: m.desecrated ? "desecrated" : "rolled",
    desecratedOnly: m.desecrated,
  };
}

/** The craft target of the custom item, as the planner takes it. */
export function customTarget(): CraftTarget {
  const stats: StatTarget[] = custom.stats.map((s) => ({
    template: s.template,
    min: null,
    max_tier: s.tier,
    kind: s.affix,
    values: [],
    origin: s.origin,
    weight: 1,
  }));
  return {
    slot: null,
    item_class: custom.itemClass || null,
    base_type: custom.base || null,
    min_item_level: Math.round(custom.level),
    stats,
    groups: [],
    notes: [],
    effects: custom.effects.map((e) => ({ ...e })),
  };
}
