// Preview mocks of chunk C (Guia e Ajustes), change overlay-ia-personagem-hub. Chunk C owns this file:
// add or override commands here (and query parameters for new states) instead of editing
// fixtures.ts, so the three chunks never touch the same file. Called by ../main.ts before mount.
//
// &guide=off   the active guide off (Guia › Campanha points to Ajustes › No jogo)
// &guide=map   the player in a map: the campaign is behind, Guia opens on Níveis da build
import type { GuideState } from "../../../src/lib/activeGuide";

export function extend(commands: Record<string, unknown>, q: URLSearchParams): void {
  const guide = q.get("guide");
  const base = commands.get_active_guide as GuideState | undefined;
  if (!base) return;
  if (guide === "off") {
    commands.get_active_guide = { ...structuredClone(base), active: false };
  } else if (guide === "map") {
    const g = structuredClone(base);
    g.campaign.act = 6;
    g.campaign.area = "Savannah";
    g.campaign.place = { area: "Savannah", kind: "map", highlights: [] };
    g.campaign.zones = g.campaign.zones.map((z) => ({ ...z, current: false, checked: !z.town }));
    commands.get_active_guide = g;
  }
}
