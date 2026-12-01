/**
 * Cross-feature navigation (docs/architecture.md, "UI navigation"; ADR 0009).
 *
 * Every view of the overlay is a `Route`, and every link between features is a call to
 * `navigate` with the context the next view needs: from a priced item to "compare to my
 * slot" or "craft this", from a build slot to its craft plan or upgrades, from a guide
 * step to the gear it asks for. Views never import each other; they only navigate.
 *
 * App.svelte renders the panel of `nav.route` (every view has its own) and
 * offers back; a panel links to another feature by calling `navigate`, never by importing
 * it. The checked item itself stays on the Rust side (`get_last_check`).
 *
 * Navigating never starts a server action: a view opened by a link shows cached results
 * and waits for the player's click before any trade search (ADR 0002, 0005, 0006).
 */

/** Where a link came from, so the next view can offer "back" and keep the context. */
export type ItemSource =
  /** The last price-checked item (held by the Rust side; the UI never re-reads the clipboard). */
  | { kind: "last_checked" }
  /** The build's item in a PoB slot ("Body Armour", "Ring 1"...). */
  | { kind: "slot"; slot: string }
  /** An item built by hand in the Craft tab (the target is `craftCustomStore`'s, kept in memory). */
  | { kind: "custom" };

export type Route =
  /** The price check result (default view). */
  | { view: "price" }
  /** The imported build: summary, equipment and build cost. */
  | { view: "build" }
  /** The build guide at the character's position; `stepId` scrolls to a step. */
  | { view: "guide"; stepId?: string }
  /** Upgrade suggestions, all slots or one; `compare` puts an item side by side with the slot. */
  | { view: "upgrades"; slot?: string; compare?: ItemSource }
  /** The Craft tab: the plan for a source, or (no target) the screen to choose one. */
  | { view: "craft"; target?: ItemSource }
  /** The assistant chat; `prompt` pre-fills (never sends) a question. */
  | { view: "agent"; prompt?: string }
  /** The loot filter (a sub-view of Upgrades): read the player's filter, generate blocks, save a new file. */
  | { view: "filter" }
  /** Wealth over time: gear (last build price) and the currency the player typed in. */
  | { view: "wealth" }
  | { view: "settings" };

export type View = Route["view"];

const MAX_HISTORY = 20;

/** Current route and a short back stack. */
export const nav = $state<{ route: Route; history: Route[] }>({
  route: { view: "price" },
  history: [],
});

/** Opens a view. The previous route goes on the back stack (capped); opening the route
 * already shown does nothing. */
export function navigate(route: Route) {
  if (JSON.stringify(route) === JSON.stringify(nav.route)) return;
  nav.history = [...nav.history, nav.route].slice(-MAX_HISTORY);
  nav.route = route;
}

/** Whether `back` leaves the current view (anything but the price view with no history). */
export function canGoBack(): boolean {
  return nav.history.length > 0 || nav.route.view !== "price";
}

/** Back to the previous view, or the price check when there is none. */
export function back() {
  const previous = nav.history.at(-1);
  nav.history = nav.history.slice(0, -1);
  nav.route = previous ?? { view: "price" };
}

/**
 * A new price check always shows the price view and clears the back stack, as the
 * overlay does today when the hotkey is pressed.
 */
export function showPriceCheck() {
  nav.history = [];
  nav.route = { view: "price" };
}
