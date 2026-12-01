import { test } from "node:test";
import assert from "node:assert/strict";
import { ageOf, modTemplate } from "./listingText.ts";

test("a mod line has the same template at any value", () => {
  assert.equal(modTemplate("+68 to maximum Life"), modTemplate("+30 to maximum Life"));
  assert.equal(modTemplate("+31% to Fire Resistance"), "#% to fire resistance");
  assert.equal(modTemplate("Adds 9 to 17 Physical Damage"), "adds # to # physical damage");
  assert.notEqual(modTemplate("+68 to maximum Life"), modTemplate("+68 to maximum Mana"));
});

test("the age of a listing reads in the locale", () => {
  const now = Date.parse("2026-11-30T12:00:00Z");
  assert.equal(ageOf("2026-11-27T12:00:00Z", "en", now), "3 days ago");
  assert.equal(ageOf("2026-11-30T09:00:00Z", "en", now), "3 hours ago");
  assert.equal(ageOf("not a time", "en", now), null);
  assert.equal(ageOf(null, "en", now), null);
});
