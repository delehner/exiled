// The Guia tab's campaign helpers (change overlay-ia-personagem-hub, chunk C).
import { test } from "node:test";
import assert from "node:assert/strict";
import { actRings, campaignOver, doneCount, doneZones, laterZones, nextZones } from "./campaign.ts";

const zone = (area, extra = {}) => ({
  area,
  town: false,
  side: false,
  waypoint: true,
  current: false,
  done: false,
  visited: false,
  checked: false,
  tasks: [],
  highlights: [],
  ...extra,
});

const ACT1 = [
  zone("Riverbank", { checked: true }),
  zone("Clearfell Encampment", { town: true }),
  zone("Clearfell", { checked: true }),
  zone("Mud Burrow", { side: true }),
  zone("Grelwood", { checked: true }),
  zone("Grim Tangle", { current: true }),
  zone("Cemetery"),
  zone("Tomb"),
  zone("Freythorn", { side: true }),
  zone("Ogham Farmlands"),
];

test("done count ignores towns", () => {
  assert.equal(doneCount(ACT1), 3);
  assert.equal(doneCount([zone("Town", { town: true, checked: true })]), 0);
});

test("act rings: past acts full, current by ticks, later empty", () => {
  const rings = actRings(2, ACT1, 4);
  assert.deepEqual(
    rings.map((r) => [r.act, r.current]),
    [
      [1, false],
      [2, true],
      [3, false],
      [4, false],
    ],
  );
  assert.equal(rings[0].fraction, 1);
  assert.equal(rings[1].fraction, 3 / 9);
  assert.equal(rings[2].fraction, 0);
  assert.ok(actRings(null, ACT1).every((r) => r.fraction === 0 && !r.current));
  assert.equal(actRings(1, [], 2)[0].fraction, 0);
});

test("next zones: the three after the current one, unticked, no towns", () => {
  assert.deepEqual(
    nextZones(ACT1).map((z) => z.area),
    ["Cemetery", "Tomb", "Freythorn"],
  );
  // Outside the act's zones (a hideout): after the last ticked zone.
  const away = ACT1.map((z) => ({ ...z, current: false }));
  assert.deepEqual(
    nextZones(away, 2).map((z) => z.area),
    ["Grim Tangle", "Cemetery"],
  );
});

test("done and later zones split the rest of the act", () => {
  assert.deepEqual(
    doneZones(ACT1).map((z) => z.area),
    ["Riverbank", "Clearfell", "Grelwood"],
  );
  assert.deepEqual(
    laterZones(ACT1).map((z) => z.area),
    ["Mud Burrow", "Ogham Farmlands"],
  );
});

test("campaign over: in a map, or the last act all ticked", () => {
  const base = { act: 1, area: null, zones: ACT1, level: 1, class: null, passives_pending: 0, trial: null, open: [], place: null, character_known: true };
  assert.equal(campaignOver(null), false);
  assert.equal(campaignOver(base), false);
  assert.equal(campaignOver({ ...base, place: { area: "Map", kind: "map", highlights: [] }, zones: ACT1.map((z) => ({ ...z, current: false })) }), true);
  assert.equal(campaignOver({ ...base, place: { area: "Ritual", kind: "content", highlights: [] }, zones: [] }), true);
  assert.equal(campaignOver({ ...base, place: { area: "Town", kind: "town", highlights: [] }, zones: [] }), false);
  assert.equal(campaignOver({ ...base, act: 6, zones: [zone("A", { checked: true }), zone("T", { town: true })] }), true);
  assert.equal(campaignOver({ ...base, act: 6, zones: [zone("A", { checked: true }), zone("B")] }), false);
});
