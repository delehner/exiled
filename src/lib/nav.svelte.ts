/**
 * Cross-feature navigation (docs/architecture.md, "UI navigation"; ADR 0009; change
 * overlay-ia-personagem-hub).
 *
 * The overlay has five tabs (`Tab`): Personagem (`character`, with the sub-tabs Resumo, Build,
 * Equip. and Melhorias), Preço, Guia, Riqueza and Ajustes. Craft, the assistant and the loot
 * filter are sub-screens (`SubScreen`): they open from a link or the header's "IA" button and
 * offer "Voltar". Every link between features is a call to `navigate` with the context the next
 * view needs; views never import each other.
 *
 * The routes of the old seven-tab bar (`build`, `upgrades`) are still accepted by `navigate` and
 * mapped to their place in the Personagem tab (`LegacyRoute`), so the Rust events
 * (`open-build`, `open-guide`, `open-settings`) and the older panels keep working unchanged.
 *
 * Navigating never starts a server action: a view opened by a link shows cached results
 * and waits for the player's click before any trade search (ADR 0002, 0005, 0006).
 */

import { normalize, type LegacyRoute, type Route, type Tab } from "./routes";

export * from "./routes";

const MAX_HISTORY = 20;

/** Current route and a short back stack. */
export const nav = $state<{ route: Route; history: Route[] }>({
  route: { view: "price" },
  history: [],
});

/** Opens a view. The previous route goes on the back stack (capped); opening the route
 * already shown does nothing. */
export function navigate(to: Route | LegacyRoute) {
  const route = normalize(to);
  if (JSON.stringify(route) === JSON.stringify(nav.route)) return;
  nav.history = [...nav.history, nav.route].slice(-MAX_HISTORY);
  nav.route = route;
}

/** Opens a tab from the tab bar at its start (Personagem at Resumo). Same back stack as
 * `navigate`; a click on the tab already open does nothing. */
export function openTab(tab: Tab) {
  if (nav.route.view === tab) return;
  navigate({ view: tab });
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
