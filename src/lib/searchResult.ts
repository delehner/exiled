/**
 * The item view shows one trade search result at a time: the price, its confidence and the
 * listings all come from the last search that ran, and a search that found nothing hides
 * any earlier price instead of sitting next to it. Plain functions over the item view's
 * state (`itemHubStore`), so the rules are tested without the UI.
 */
import type { ListingsPage, Quote, TradeFilters } from "./types";

export interface SearchState {
  /** Counts the presses: a result for an older item is dropped. */
  seq: number;
  /** The quote of the last "Search again"; replaces the check's quote. */
  edited: Quote | null;
  /** The last "Search again" ran with filters other than the item's default search. */
  changed: boolean;
  /** The filters of the last "Search again" ("Listings" searches with them). */
  filters: TradeFilters | null;
  page: ListingsPage | null;
  /** `"no_listings"` when the last search found nothing; other text is an error. */
  error: string | null;
}

/** The filters differ from the default search (key order is the same: both are copies of it). */
export function changedFrom(searched: TradeFilters, initial: TradeFilters): boolean {
  return JSON.stringify(searched) !== JSON.stringify(initial);
}

/**
 * "Search again" finished: `quote` null = it found no listings. `seq` is the press the
 * search started on; a result for an older press is dropped (`false`), so another item's
 * search never lands on this one.
 */
export function applySearch(s: SearchState, seq: number, quote: Quote | null, searched: TradeFilters, changed: boolean): boolean {
  if (s.seq !== seq) return false;
  s.edited = quote;
  s.changed = changed;
  s.filters = searched;
  s.page = null;
  s.error = quote ? null : "no_listings";
  return true;
}

/** A new price check of the item: its default search is shown again, nothing of an earlier search. */
export function applyCheck(s: SearchState) {
  // Listings of an earlier "Search again" are not the default search's.
  if (s.filters) s.page = null;
  s.edited = null;
  s.changed = false;
  s.filters = null;
  s.error = null;
}

/** The price to show: none while the last search's answer is "no listings". */
export function shownQuote(s: SearchState, checkQuote: Quote | null): Quote | null {
  if (s.error === "no_listings") return null;
  return s.edited ?? checkQuote;
}

/** The price is marked "edited search" only when the player changed the filters. */
export function isEdited(s: SearchState): boolean {
  return s.edited !== null && s.changed;
}
