import { test } from "node:test";
import assert from "node:assert/strict";
import { applyCheck, applySearch, changedFrom, isEdited, shownQuote } from "./searchResult.ts";

const quote = (value) => ({ value, unit: "Exalted Orb", source: "trade", volume: 10 });
const filters = (min) => ({ stats: [{ id: "explicit.stat_681332047", label: "x", enabled: true, value: 6, min, max: 7 }] });
const fresh = () => ({ edited: null, changed: false, filters: null, page: null, error: null });

test("a search that finds nothing hides the earlier price", () => {
  const s = fresh();
  applySearch(s, quote(1.9), filters(5), true);
  assert.equal(shownQuote(s, null)?.value, 1.9);
  applySearch(s, null, filters(6), true);
  assert.equal(shownQuote(s, null), null, "no stale median next to 'no listings'");
  assert.equal(shownQuote(s, quote(3)), null, "nor the check's price");
  assert.equal(s.error, "no_listings");
});

test("listings of an earlier search are dropped with a new result", () => {
  const s = fresh();
  s.page = { listings: [] };
  applySearch(s, quote(2), filters(5), false);
  assert.equal(s.page, null);
  assert.deepEqual(s.filters, filters(5), "Listings searches what the price came from");
});

test("only changed filters are an edited search", () => {
  const s = fresh();
  applySearch(s, quote(2), filters(5), false);
  assert.equal(isEdited(s), false);
  applySearch(s, quote(2), filters(4), true);
  assert.equal(isEdited(s), true);
  assert.equal(changedFrom(filters(5), filters(5)), false);
  assert.equal(changedFrom(filters(4), filters(5)), true);
});

test("a new price check clears the earlier search", () => {
  const s = fresh();
  applySearch(s, null, filters(5), true);
  s.page = { listings: [] };
  applyCheck(s);
  assert.equal(s.error, null);
  assert.equal(s.edited, null);
  assert.equal(s.filters, null);
  assert.equal(s.page, null);
  assert.equal(shownQuote(s, quote(3))?.value, 3);
  // The default search's own listings stay.
  const d = fresh();
  d.page = { listings: [] };
  applyCheck(d);
  assert.notEqual(d.page, null);
});
