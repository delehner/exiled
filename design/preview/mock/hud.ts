// The mini HUD's states for the preview: ?view=hud&hud=upgrade|same|worse|stack|loading|noprice|toast|toast-fail
import type { HudShown, HudView } from "../../../src/lib/types";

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
};

export function hudFixture(name: string | null, locale: string | null): HudShown {
  return { view: VIEWS[name ?? "upgrade"] ?? VIEWS.upgrade, locale };
}
