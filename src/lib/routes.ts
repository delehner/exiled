// The routes of the overlay (change overlay-ia-personagem-hub): types and pure helpers, no
// Svelte state, so `node --test` can load them (routes.test.mjs). The state and `navigate` are
// in nav.svelte.ts, which re-exports everything here.

/** Where a link came from, so the next view can offer "back" and keep the context. */
export type ItemSource =
  /** The last price-checked item (held by the Rust side; the UI never re-reads the clipboard). */
  | { kind: "last_checked" }
  /** The build's item in a PoB slot ("Body Armour", "Ring 1"...). */
  | { kind: "slot"; slot: string }
  /** An item built by hand in the Craft screen (the target is `craftCustomStore`'s, kept in memory). */
  | { kind: "custom" };

/** The five tabs of the tab bar, in order. */
export type Tab = "character" | "price" | "guide" | "wealth" | "settings";
export const TABS: readonly Tab[] = ["character", "price", "guide", "wealth", "settings"];

/** The sub-tabs of the Personagem tab, in order. */
export type CharacterTab = "summary" | "build" | "gear" | "upgrades";
export const CHARACTER_TABS: readonly CharacterTab[] = ["summary", "build", "gear", "upgrades"];

/** The sections of the Ajustes tab (chunk C fills them; until then the whole panel shows). */
export type SettingsSection = "general" | "hotkeys" | "ingame" | "privacy" | "assistant" | "about";

export type Route =
  /** The character hub. `tab` defaults to `summary`; `slot`/`compare` are the Melhorias context
   * (one slot, an item side by side with it). */
  | { view: "character"; tab?: CharacterTab; slot?: string; compare?: ItemSource }
  /** The price check result (default view). */
  | { view: "price" }
  /** The build guide at the character's position; `stepId` scrolls to a step. */
  | { view: "guide"; stepId?: string }
  /** Wealth over time: gear (last build price) and the currency the player typed in. */
  | { view: "wealth" }
  /** The settings; `section` opens one section. */
  | { view: "settings"; section?: SettingsSection }
  /** Sub-screen: the craft plan for a source, or (no target) the screen to choose one. */
  | { view: "craft"; target?: ItemSource }
  /** Sub-screen: the assistant chat; `prompt` pre-fills (never sends) a question. */
  | { view: "agent"; prompt?: string }
  /** Sub-screen of Melhorias: the loot filter. */
  | { view: "filter" };

/** Routes of the old tab bar, still accepted by `navigate` (mapped by `normalize`). */
export type LegacyRoute =
  /** → `{ view: "character", tab: "build" }` */
  | { view: "build" }
  /** → `{ view: "character", tab: "upgrades", slot, compare }` */
  | { view: "upgrades"; slot?: string; compare?: ItemSource };

export type View = Route["view"];
export type SubScreen = "craft" | "agent" | "filter";

/** The current route of an old-tab-bar route (identity for the current ones). */
export function normalize(route: Route | LegacyRoute): Route {
  if (route.view === "character" && !route.tab) return { ...route, tab: "summary" };
  if (route.view === "build") return { view: "character", tab: "build" };
  if (route.view === "upgrades") {
    const out: Route = { view: "character", tab: "upgrades" };
    if (route.slot !== undefined) out.slot = route.slot;
    if (route.compare !== undefined) out.compare = route.compare;
    return out;
  }
  return route;
}

/**
 * Where an F2 press that read an item lands (change f2-item-overview): always the item view in
 * the Preço tab (the item, its price and its actions), whatever the item, the view open before
 * or the "Com F2" settings. Craft is one of the item view's actions ("Craftar"), never where a
 * press lands.
 */
export function routeForCheck(): Route {
  return { view: "price" };
}

/** Whether a view is a sub-screen (craft, assistant, loot filter): no tab of its own, "Voltar". */
export function isSubScreen(view: View): view is SubScreen {
  return view === "craft" || view === "agent" || view === "filter";
}

/** The sub-tab of the Personagem tab a route shows (`summary` when it names none). */
export function characterTab(route: Route): CharacterTab {
  return route.view === "character" ? (route.tab ?? "summary") : "summary";
}

/**
 * The tab lit in the tab bar. A sub-screen keeps the tab it was opened from (the last tab route
 * in the history); with none, craft and the loot filter belong to Personagem and the assistant
 * to Preço.
 */
export function activeTab(state: { route: Route; history: Route[] }): Tab {
  if (!isSubScreen(state.route.view)) return state.route.view as Tab;
  for (let i = state.history.length - 1; i >= 0; i--) {
    const v = state.history[i].view;
    if (!isSubScreen(v)) return v as Tab;
  }
  return state.route.view === "agent" ? "price" : "character";
}

/** The view name usage telemetry knows (`AppView` in crates/telemetry, unchanged by the
 * redesign): the Personagem tab reports as `build`, its Melhorias sub-tab as `upgrades`. */
export function telemetryView(
  route: Route,
): "price" | "build" | "guide" | "upgrades" | "craft" | "agent" | "filter" | "wealth" | "settings" {
  if (route.view === "character") return characterTab(route) === "upgrades" ? "upgrades" : "build";
  return route.view;
}
