// `npm test`: the overlay side of builds per character profile (change character-profiles).
import { test } from "node:test";
import assert from "node:assert/strict";
import { buildForActive, sortSources } from "./buildLink.ts";

const build = (owner) => ({ owner, class_name: "Ranger", level: 90 });

test("the active profile's own build is rendered", () => {
  const b = build("Fenrir");
  assert.equal(buildForActive(b, "Fenrir"), b);
});

test("another profile's build is never rendered", () => {
  assert.equal(buildForActive(build("Old_Char"), "New_Char"), null);
  // No active profile (neutral state): nothing, whoever owns the payload.
  assert.equal(buildForActive(build("Old_Char"), null), null);
  assert.equal(buildForActive(build("Old_Char"), undefined), null);
  // A payload without an owner (legacy or global): never shown.
  assert.equal(buildForActive(build(null), "New_Char"), null);
  assert.equal(buildForActive({ class_name: "Ranger" }, "New_Char"), null);
  assert.equal(buildForActive(null, "New_Char"), null);
});

test("a switch A → B with a stale A payload still in flight renders nothing", () => {
  let active = "A";
  const stale = build("A");
  assert.equal(buildForActive(stale, active), stale);
  active = "B";
  assert.equal(buildForActive(stale, active), null);
  assert.equal(buildForActive(build("B"), active)?.owner, "B");
});

test("copy sources: other characters newest first, archived last", () => {
  const s = (id, saved_at, archived) => ({ id, owner: archived ? null : id, league: null, label: null, saved_at, archived });
  assert.deepEqual(
    sortSources([s("a1", 50, true), s("p1", 10, false), s("p2", 20, false), s("a2", 60, true)]).map((x) => x.id),
    ["p2", "p1", "a2", "a1"],
  );
});
