import type { CraftGroup, CraftPreset, PoolMod, StatTarget } from "./domain";
import type { MessageKey } from "./i18n/locales/en";

/** The name of each preset (`crates/crafting/src/presets.rs`): a test checks every preset has one. */
export const PRESET_NAME: Record<string, MessageKey> = {
  elemental_resistance: "craft.preset.elemental_resistance",
  resistance: "craft.preset.resistance",
  attribute: "craft.preset.attribute",
  flat_elemental_damage: "craft.preset.flat_elemental_damage",
  flat_damage: "craft.preset.flat_damage",
  skill_levels: "craft.preset.skill_levels",
  elemental_damage_percent: "craft.preset.elemental_damage_percent",
  damage_percent: "craft.preset.damage_percent",
  life_and_energy_shield: "craft.preset.life_and_energy_shield",
  defences: "craft.preset.defences",
  critical: "craft.preset.critical",
};

/** Most mods one group can ask for (an item has six affixes); the planner clamps the same. */
export const MAX_COUNT = 6;

/** A pool mod as a group member, with the group's worst tier (null = any). */
export function memberOf(m: PoolMod, tier: number | null): StatTarget {
  return {
    template: m.template,
    min: null,
    max_tier: tier,
    kind: m.affix,
    values: [],
    origin: "rolled",
    weight: 1,
  };
}

/** The pool mods of the group's members (by template), the ones the base can roll. */
function poolOf(group: CraftGroup, pool: PoolMod[]): PoolMod[] {
  const wanted = new Set(group.members.map((m) => m.template));
  return pool.filter((m) => !m.desecrated && wanted.has(m.template));
}

/** The most mods the group can give: its members' different mod groups (two of one group never roll together). */
export function maxCount(group: CraftGroup, pool: PoolMod[]): number {
  // Without the pool (still loading) every member counts as its own group.
  const known = poolOf(group, pool);
  const distinct = known.length ? new Set(known.map((m) => m.group)).size : group.members.length;
  return Math.max(1, Math.min(MAX_COUNT, distinct));
}

/** The worst tier shared by all members (null when none has one or they differ). */
export function groupTier(group: CraftGroup): number | null {
  const tiers = new Set(group.members.map((m) => m.max_tier));
  return tiers.size === 1 ? ([...tiers][0] ?? null) : null;
}

/** The preset whose mods the group lists exactly (in any order), if any. */
export function presetOf(group: CraftGroup, presets: CraftPreset[]): CraftPreset | null {
  const have = new Set(group.members.map((m) => m.template));
  return presets.find((p) => p.members.length === have.size && p.members.every((x) => have.has(x))) ?? null;
}

/** A new group from one stat the player wants broader: the first preset that lists it, else the stat alone. */
export function broaden(stat: StatTarget, pool: PoolMod[], presets: CraftPreset[]): CraftGroup {
  const tier = stat.max_tier;
  const preset = presets.find((p) => p.members.includes(stat.template));
  const templates = preset ? preset.members : [stat.template];
  const members = templates.map((tpl) => {
    const m = pool.find((x) => x.template === tpl && !x.desecrated);
    return m ? memberOf(m, tier) : { ...stat, template: tpl, max_tier: tier, min: null, values: [] };
  });
  return { count: 1, members, preset: preset?.id ?? null, label: null };
}

/** A new group from a preset. */
export function fromPreset(preset: CraftPreset, pool: PoolMod[], count = 1, tier: number | null = null): CraftGroup {
  const members: StatTarget[] = [];
  for (const tpl of preset.members) {
    const m = pool.find((x) => x.template === tpl && !x.desecrated);
    if (m) members.push(memberOf(m, tier));
  }
  return { count, members, preset: preset.id, label: null };
}

/** Ticks or unticks one pool mod in the group (kept in pool order); the count stays within what the members can give. */
export function toggleMember(group: CraftGroup, mod: PoolMod, on: boolean, pool: PoolMod[], presets: CraftPreset[]): CraftGroup {
  const tier = groupTier(group);
  const has = group.members.some((m) => m.template === mod.template);
  let members = group.members;
  if (on && !has) members = [...members, memberOf(mod, tier)];
  if (!on && has) members = members.filter((m) => m.template !== mod.template);
  const next: CraftGroup = { ...group, members };
  next.count = Math.min(Math.max(1, group.count), maxCount(next, pool));
  next.preset = presetOf(next, presets)?.id ?? null;
  return next;
}

/** Sets one worst tier on every member (null = any). */
export function setTier(group: CraftGroup, tier: number | null): CraftGroup {
  return { ...group, members: group.members.map((m) => ({ ...m, max_tier: tier })) };
}

/** The group as one plain stat again: its first member. */
export function toOne(group: CraftGroup): StatTarget | null {
  return group.members[0] ? { ...group.members[0] } : null;
}
