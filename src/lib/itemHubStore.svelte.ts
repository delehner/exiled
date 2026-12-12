/**
 * State of the item view for the current price-check press, kept outside the component so
 * it survives a trip to another tab and back (the component is rebuilt when the view
 * changes). A new press resets it.
 *
 * Policy: nothing here runs a trade search by itself. `loadListings` and `loadDefaultSearch`
 * run from a click in the item view, or from the hotkey press when the player turned the
 * action on in the settings ("When I press the price-check hotkey").
 */
import { invoke } from "@tauri-apps/api/core";
import { describeSearchError } from "./searchError";
import { applyCheck, applySearch } from "./searchResult";
import { loadRecent, pushRecent, saveRecent, type PricedCheck, type RecentItem } from "./price/recent";
import { track } from "./telemetry";
import type { ItemSearch, ListingsPage, Quote, TradeFilters } from "./types";

export type HubPanel = "none" | "filters" | "listings" | "buy";

export const hub = $state<{
  /** Counts the presses; a result for an older one is dropped. */
  seq: number;
  panel: HubPanel;
  /** A price lookup is running (started by the press or by "Check price"). */
  pricing: boolean;
  page: ListingsPage | null;
  loading: boolean;
  error: string | null;
  /** When the rate limiter lets the next search through (ms), 0 when it does. */
  waitUntil: number;
  /** The item's default search, once "Filters" built it (when the price check did not). */
  defaultSearch: ItemSearch | null;
  /** The quote of "Search again"; replaces the check's quote. */
  edited: Quote | null;
  /** The last "Search again" ran with filters other than the item's default search. */
  changed: boolean;
  /**
   * The filters of the last "Search again", for "Listings" to search with: the listings are
   * always those of the search the price came from (edits not searched yet don't count).
   */
  filters: TradeFilters | null;
  /** The press asked for the listings once the price is in. */
  autoListings: boolean;
}>({
  seq: 0,
  panel: "none",
  pricing: false,
  page: null,
  loading: false,
  error: null,
  waitUntil: 0,
  defaultSearch: null,
  edited: null,
  changed: false,
  filters: null,
  autoListings: false,
});

/**
 * "Recentes" of the Preço tab (price/recent.ts): the last priced items, kept on this machine.
 * `open` is the one reopened from the list (its stored result, no new search); a new press
 * closes it. Rust keeps only the last press (`last_check`), so nothing that reads it runs on
 * a reopened item.
 */
export const recent = $state<{ items: RecentItem[]; open: RecentItem | null }>({ items: loadRecent(), open: null });

/** The press already kept in "Recentes" (each press is kept once, never again on a remount). */
let rememberedSeq = -1;

/** Keeps the priced check of the current press at the top of "Recentes" (`league` = the League
 * setting it was priced under). Once per press: going back to Preço does not move it again. */
export function rememberCheck(check: PricedCheck, league: string | null) {
  if (rememberedSeq === hub.seq) return;
  rememberedSeq = hub.seq;
  const items = pushRecent(recent.items, $state.snapshot(check) as PricedCheck, league, Date.now());
  recent.items = items;
  saveRecent(items);
}

/** Shows a recent item's stored result (null: back to the last press). Never searches. */
export function reopen(item: RecentItem | null) {
  recent.open = item;
}

export function resetHub(pricing: boolean, autoListings: boolean) {
  recent.open = null;
  hub.seq += 1;
  hub.panel = "none";
  hub.pricing = pricing;
  hub.page = null;
  hub.loading = false;
  hub.error = null;
  hub.waitUntil = 0;
  hub.defaultSearch = null;
  hub.edited = null;
  hub.changed = false;
  hub.filters = null;
  hub.autoListings = autoListings;
}

/** A "Search again" finished (`quote` null = no listings): its result replaces what was shown. */
export function searchedAgain(seq: number, quote: Quote | null, searched: TradeFilters, changed: boolean) {
  applySearch(hub, seq, quote, searched, changed);
}

/** A new price check of the item arrived. */
export function checkArrived() {
  hub.pricing = false;
  applyCheck(hub);
}

function fail(e: unknown) {
  const d = describeSearchError(e);
  if (d.waitSecs > 0) hub.waitUntil = Date.now() + d.waitSecs * 1000;
  hub.error = d.noListings ? null : d.text;
  if (!d.noListings) track({ type: "error_shown", code: d.waitSecs > 0 ? "rate_limited" : "trade_search" });
}

/** The listings of the item's search (the edited filters when there are any): one search and one fetch at most. */
export async function loadListings(panel: "listings" | "buy") {
  if (hub.loading) return;
  track({ type: "hub_action", action: "listings" });
  const seq = hub.seq;
  hub.panel = panel;
  hub.loading = true;
  hub.error = null;
  try {
    const filters = hub.filters ? $state.snapshot(hub.filters) : null;
    const page = await invoke<ListingsPage>("get_listings", { filters });
    if (hub.seq === seq) hub.page = page;
  } catch (e) {
    if (hub.seq === seq) {
      hub.page = null;
      const d = describeSearchError(e);
      if (d.noListings) hub.error = "no_listings";
      else fail(e);
    }
  } finally {
    if (hub.seq === seq) hub.loading = false;
  }
}

/** The default search for the "Filters" panel, when the price check did not bring it. */
export async function loadDefaultSearch() {
  if (hub.loading || hub.defaultSearch) return;
  const seq = hub.seq;
  hub.loading = true;
  hub.error = null;
  try {
    const search = await invoke<ItemSearch>("get_item_search");
    if (hub.seq === seq) hub.defaultSearch = search;
  } catch (e) {
    if (hub.seq === seq) fail(e);
  } finally {
    if (hub.seq === seq) hub.loading = false;
  }
}

/** "Check price": the same lookup the hotkey runs when it is automatic; the answer arrives as a `check` event. */
export async function checkPrice() {
  if (hub.pricing) return;
  track({ type: "hub_action", action: "check_price" });
  hub.pricing = true;
  hub.error = null;
  try {
    await invoke("check_price");
  } catch (e) {
    hub.pricing = false;
    fail(e);
  }
}
