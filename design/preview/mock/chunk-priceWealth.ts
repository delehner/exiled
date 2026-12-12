// Preview mocks of chunk B (Preço e Riqueza), change overlay-ia-personagem-hub. Chunk B owns this file:
// add or override commands here (and query parameters for new states) instead of editing
// fixtures.ts, so the three chunks never touch the same file. Called by ../main.ts before mount.
//
// ?view=price&price=empty: no F2 yet ("Mouse no item + F2" and the recent items)
// ?view=price&price=stored: a recent item reopened (its stored price, the last-check actions off)
// ?view=price&recent=0: no recent items
import { CHECK, EVENTS } from "./fixtures";
import { recent, reopen } from "../../../src/lib/itemHubStore.svelte";
import { pushRecent, type PricedCheck } from "../../../src/lib/price/recent";

const quote = (value: number, unit: string, source: "trade" | "poe2scout" = "poe2scout") => ({
  source,
  source_url: null,
  league: "Dawn of the Hunt",
  value,
  unit,
  low: null,
  high: null,
  volume: 40,
  skipped_mods: [],
  filters: null,
  icon: null,
  fetched_at: null,
  ninja_unreachable: false,
  ninja_pair: null,
});
const item = (over: Record<string, unknown>) => ({
  item_class: "Rings",
  rarity: "unique",
  name: null,
  base_type: "",
  item_level: null,
  corrupted: false,
  unidentified: false,
  stack_size: null,
  modifiers: [],
  language: "en",
  ...over,
});
const RECENTS = [
  { status: "priced", item: item({ item_class: "Omen", rarity: "currency", base_type: "Omen of Amelioration", stack_size: { current: 10, max: 10 } }), quote: quote(126, "Exalted Orb") },
  { status: "priced", item: item({ item_class: "Boots", name: "Wanderlust", base_type: "Wrapped Sandals", item_level: 12 }), quote: quote(2, "Divine Orb") },
] as unknown as PricedCheck[];

export function extend(commands: Record<string, unknown>, q: URLSearchParams): void {
  // The guide's "price this gear" (a trade price, like the price check): unmocked it answered
  // null, which the monkey reached from any tab. Kept if another chunk mocks it.
  commands.price_guide_gear ??= { ...quote(18, "Exalted Orb", "trade"), low: 14, high: 25, volume: 9 };
  const view = q.get("view") ?? "price";
  if (view !== "price") return;
  if (q.get("recent") !== "0") {
    let items = recent.items;
    const now = Date.now();
    [...RECENTS, CHECK as PricedCheck].forEach((c, i) => (items = pushRecent(items, c, null, now - (RECENTS.length - i) * 60_000)));
    recent.items = items;
  }
  const state = q.get("price");
  if (state === "empty" || state === "stored") delete EVENTS.check;
  if (state === "stored") reopen(recent.items.find((r) => r.check.item.name === "Storm Loop") ?? null);
}
