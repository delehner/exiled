// `npm test`: the helpers behind broadened craft targets (groups of mods).
import { test } from "node:test";
import assert from "node:assert/strict";
import { broaden, fromPreset, groupTier, maxCount, presetOf, setTier, toggleMember, toOne } from "./craftGroups.ts";

const mod = (template, group = template, affix = "suffix") => ({ template, group, affix, tiers: 3, best_tier: 1, desecrated: false });
const FIRE = mod("+#% to Fire Resistance", "FireRes");
const COLD = mod("+#% to Cold Resistance", "ColdRes");
const LIGHT = mod("+#% to Lightning Resistance", "LightRes");
const CHAOS = mod("+#% to Chaos Resistance", "ChaosRes");
const LIFE = mod("+# to maximum Life", "Life", "prefix");
const pool = [LIFE, FIRE, COLD, LIGHT, CHAOS];
const presets = [
  { id: "elemental_resistance", members: [FIRE.template, COLD.template, LIGHT.template] },
  { id: "resistance", members: [FIRE.template, COLD.template, LIGHT.template, CHAOS.template] },
];
const stat = (template, max_tier = null) => ({ template, min: null, max_tier, kind: "suffix", values: [], origin: "rolled", weight: 1 });

test("broadening a stat takes the first preset that lists it, with the stat's tier", () => {
  const g = broaden(stat(FIRE.template, 2), pool, presets);
  assert.equal(g.preset, "elemental_resistance");
  assert.equal(g.count, 1);
  assert.deepEqual(g.members.map((m) => m.template), presets[0].members);
  assert.equal(groupTier(g), 2);
});

test("a stat no preset lists becomes a group of itself, to tick more mods into", () => {
  const g = broaden(stat(LIFE.template), pool, presets);
  assert.equal(g.preset, null);
  assert.deepEqual(g.members.map((m) => m.template), [LIFE.template]);
});

test("the count never passes the different mod groups of the members", () => {
  const g = fromPreset(presets[0], pool, 2);
  assert.equal(maxCount(g, pool), 3);
  // Two members sharing one mod group give one mod at most.
  const dup = mod("+#% to Fire Resistance (alt)", "FireRes");
  const both = { ...g, members: [stat(FIRE.template), stat(dup.template)] };
  assert.equal(maxCount(both, [...pool, dup]), 1);
  // Still loading: every member counts.
  assert.equal(maxCount(g, []), 3);
});

test("unticking a member lowers the count that no longer fits and drops the preset mark", () => {
  const g = fromPreset(presets[0], pool, 3);
  const next = toggleMember(g, LIGHT, false, pool, presets);
  assert.equal(next.members.length, 2);
  assert.equal(next.count, 2);
  assert.equal(next.preset, null);
  // Ticking it back restores the preset.
  const back = toggleMember(next, LIGHT, true, pool, presets);
  assert.equal(back.preset, "elemental_resistance");
});

test("presetOf finds the preset a group lists exactly, in any order", () => {
  const g = fromPreset(presets[1], pool);
  assert.equal(presetOf({ ...g, members: [...g.members].reverse() }, presets)?.id, "resistance");
  assert.equal(presetOf({ ...g, members: g.members.slice(1) }, presets), null);
});

test("tier and back to one mod", () => {
  const g = setTier(fromPreset(presets[0], pool), 3);
  assert.equal(groupTier(g), 3);
  assert.equal(groupTier(setTier(g, null)), null);
  assert.equal(toOne(g)?.template, FIRE.template);
  assert.equal(toOne({ ...g, members: [] }), null);
});

import { readFileSync } from "node:fs";
import { PRESET_NAME } from "./craftGroups.ts";
import { dropGroups, issueGroups, issueMessage, reduceTo } from "./craftIssues.ts";

test("every preset the engine derives has a name", () => {
  const src = readFileSync(new URL("../../crates/crafting/src/presets.rs", import.meta.url), "utf8");
  const ids = [...src.matchAll(/^\s*\("([a-z_]+)",/gm)].map((m) => m[1]);
  assert.ok(ids.length >= 10, `found ${ids.length} preset ids`);
  for (const id of ids) assert.ok(PRESET_NAME[id], `no name for preset ${id}`);
  assert.deepEqual(Object.keys(PRESET_NAME).sort(), [...ids].sort());
});

test("group issues point at groups, say what to drop and how far to lower the count", () => {
  const issues = [
    { code: "group_too_few", count: 3, available: 2, stats: [], drop: [], groups: [1], drop_groups: [] },
    { code: "groups_shortage", slots: 4, mods: 3, stats: [0], drop: [], groups: [0, 1], drop_groups: [0] },
  ];
  assert.deepEqual(issueGroups(issues), [0, 1]);
  assert.deepEqual(dropGroups(issues), [0]);
  assert.equal(reduceTo(issues, 1), 2);
  assert.equal(reduceTo(issues, 0), null);
  assert.equal(issueMessage(issues[0]).key, "craft.issue.groupTooFew");
});
