// The mini HUD's states for the preview:
// ?view=hud&hud=upgrade|same|worse|stack|loading|noprice|toast|toast-fail|inventory|calibrate
import type { HudShown, HudView } from "../../../src/lib/types";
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
  inventory: {
    kind: "inventory",
    columns: 12,
    rows: 5,
    cells: [
      { column: 0, row: 0, trend: "upgrade", price: { amount: 2.5, unit: "Divine Orb" } },
      { column: 2, row: 0, trend: "same", price: { amount: 38, unit: "Exalted Orb" } },
      { column: 4, row: 1, trend: "worse", price: { amount: 4, unit: "Exalted Orb" } },
      { column: 7, row: 2, trend: "upgrade", price: null },
      { column: 10, row: 3, trend: null, price: { amount: 0.21, unit: "Exalted Orb" } },
      { column: 11, row: 4, trend: "worse", price: null },
    ],
  },
  calibrate: { kind: "calibrate", step: 0 },
  ...GUIDE_VIEWS,
};

export function hudFixture(name: string | null, locale: string | null): HudShown {
  return { view: VIEWS[name ?? "upgrade"] ?? VIEWS.upgrade, locale };
}
