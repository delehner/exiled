// The mini HUD's states for the preview:
// ?view=hud&hud=upgrade|same|worse|stack|loading|noprice|toast|toast-fail|values-on|values-off|inventory|inventory-values-on|calibrate|pick
import type { HudIcon, HudShown, HudView } from "../../../src/lib/types";
import { GUIDE_VIEWS } from "./activeGuide";

const ring = (trend: "upgrade" | "same" | "worse", amount: number, unit: string): HudView => ({
  kind: "item",
  id: 1,
  name: "Doom Loop",
  rarity: "rare",
  verdict: { slot: "Ring 2", trend },
  price: { each: { amount, unit }, stack: null, total: null, source: "trade", league: "Standard" },
  loading: false,
});

// The icons window covers the equipment (9.65 cells above the grid) and the 12×5 grid:
// 12 × 14.65 cells. Areas in cells as in `domain::inventory` (SLOTS), turned into percent.
const WIDE = 12;
const TALL = 14.65;
const TOP = 9.65;
const at = ([x, y, w, h]: number[]): HudIcon["area"] => [
  (x / WIDE) * 100,
  ((y + TOP) / TALL) * 100,
  (w / WIDE) * 100,
  (h / TALL) * 100,
];
const cell = (column: number, row: number) => at([column, row, 1, 1]);
const icon = (area: HudIcon["area"], trend: HudIcon["trend"], price: HudIcon["price"], equipped = false): HudIcon => ({
  id: 1,
  slot: null,
  area,
  equipped,
  trend,
  price,
});
const INVENTORY_ICONS: HudIcon[] = [
  // Equipped (F2 on the slot, or the Build view's captured gear price).
  icon(at([0.88, -9.11, 2.14, 4.13]), "same", { amount: 1.2, unit: "Divine Orb" }, true),
  icon(at([4.81, -9.34, 2.14, 2.1]), "upgrade", { amount: 12, unit: "Exalted Orb" }, true),
  icon(at([8.73, -9.11, 2.14, 4.13]), null, { amount: 3, unit: "Exalted Orb" }, true),
  icon(at([4.81, -7.12, 2.14, 3.13]), "worse", { amount: 0.04, unit: "Divine Orb" }, true),
  icon(at([7.27, -7.34, 1.11, 1.11]), null, { amount: 249, unit: "Divine Orb" }, true),
  icon(at([3.32, -6.12, 1.11, 1.11]), "same", { amount: 8, unit: "Exalted Orb" }, true),
  icon(at([7.27, -6.12, 1.11, 1.11]), null, null, true),
  icon(at([2.32, -4.86, 2.14, 2.14]), "upgrade", { amount: 25, unit: "Exalted Orb" }, true),
  icon(at([4.81, -3.86, 2.14, 1.11]), null, { amount: 2, unit: "Exalted Orb" }, true),
  icon(at([7.27, -4.86, 2.14, 2.14]), null, { amount: 900, unit: "Divine Orb" }, true),
  icon(at([2.85, -2.64, 1.08, 2.08]), null, { amount: 1, unit: "Exalted Orb" }, true),
  icon(at([7.8, -2.64, 1.08, 2.08]), null, { amount: 0.5, unit: "Exalted Orb" }, true),
  // The grid.
  icon(cell(0, 0), "upgrade", { amount: 2.5, unit: "Divine Orb" }),
  icon(cell(2, 0), "same", { amount: 38, unit: "Exalted Orb" }),
  icon(cell(4, 1), "worse", { amount: 4, unit: "Exalted Orb" }),
  icon(cell(7, 2), "upgrade", null),
  icon(cell(10, 3), null, { amount: 0.21, unit: "Exalted Orb" }),
  icon(cell(11, 4), "worse", null),
];

const VIEWS: Record<string, HudView> = {
  upgrade: ring("upgrade", 2.5, "Divine Orb"),
  same: ring("same", 38, "Exalted Orb"),
  worse: ring("worse", 4, "Exalted Orb"),
  stack: {
    kind: "item",
    id: 2,
    name: "Chaos Orb",
    rarity: "currency",
    verdict: null,
    price: {
      each: { amount: 0.21, unit: "Exalted Orb" },
      stack: 20,
      total: { amount: 4.2, unit: "Exalted Orb" },
      source: "poe.ninja",
      league: "Standard",
    },
    loading: false,
  },
  loading: { kind: "item", id: 3, name: "Grim Coil", rarity: "rare", verdict: { slot: "Ring 1", trend: "upgrade" }, price: null, loading: true },
  noprice: { kind: "item", id: 4, name: "Grim Coil", rarity: "rare", verdict: { slot: "Ring 1", trend: "upgrade" }, price: null, loading: false },
  toast: { kind: "toast", toast: "filled" },
  "toast-fail": { kind: "toast", toast: "not_game" },
  // The equipped-values hotkey's toasts (F10), for the site's guides.
  "values-on": { kind: "toast", toast: "values_on" },
  "values-off": { kind: "toast", toast: "values_off" },
  inventory: { kind: "inventory", icons: INVENTORY_ICONS },
  // F10 with the panel open: the icons drawn again at once, "Values: on" over them.
  "inventory-values-on": { kind: "inventory", icons: INVENTORY_ICONS, notice: "values_on" },
  calibrate: { kind: "calibrate", step: 0 },
  // "Which character?" after a login the first zone did not recognize (change
  // auto-reconfirm-character): the player's own saved characters, most recent first.
  pick: {
    kind: "pick",
    id: 2,
    choices: [
      { name: "Fenrir", class: "Deadeye", level: 92, here: true },
      { name: "Lyra_Stormweaver", class: "Stormweaver", level: 71, here: false },
      { name: "Old_Mercenary", class: "Witch Hunter", level: 96, here: false },
      { name: "Ashen_Kai", class: "Monk", level: null, here: false },
    ],
  },
  ...GUIDE_VIEWS,
};

export function hudFixture(name: string | null, locale: string | null): HudShown {
  // `toast:<kind>`: any hotkey toast (HudToast), to check every one fits its window.
  if (name?.startsWith("toast:")) return { view: { kind: "toast", toast: name.slice(6) } as HudView, locale };
  return { view: VIEWS[name ?? "upgrade"] ?? VIEWS.upgrade, locale };
}
