/**
 * The Guia tab's campaign view (change overlay-ia-personagem-hub, chunk C): pure helpers over
 * `GuideState.campaign` (src/lib/activeGuide.ts), tested in campaign.test.mjs. Nothing here
 * marks anything: marks come only from the player's click or a live log line, in Rust.
 */
import type { GuideState, HighlightKind, ZoneView } from "../activeGuide";
import type { LucideName } from "../ui/lucide";

type Campaign = GuideState["campaign"];

/** PoE 2 1.0: Acts 1 to 6 (the interludes became Acts 5 and 6). */
export const ACTS = 6;

/** Zones after the current one shown under the "Você está aqui" card. */
export const NEXT_ZONES = 3;

/** The icon of a highlight row, per kind. */
export const HIGHLIGHT_ICON: Record<HighlightKind, LucideName> = {
  boss: "skull",
  quest: "flag",
  item: "gem",
  reward: "sparkles",
  trial: "shield",
  waypoint: "flag",
  exit: "chevron-right",
  side: "map",
  npc: "user-round",
  loot: "coins",
  mechanic: "settings",
  danger: "triangle-alert",
  layout: "map",
  content: "sparkles",
};

/** Zones the player can tick (towns are never marked). */
export function markable(zones: ZoneView[]): ZoneView[] {
  return zones.filter((z) => !z.town);
}

/** How many zones of the act the player ticked. */
export function doneCount(zones: ZoneView[]): number {
  return markable(zones).filter((z) => z.checked).length;
}

export interface ActRing {
  act: number;
  /** 0..1 of the ring drawn. */
  fraction: number;
  current: boolean;
}

/**
 * One ring per act: the acts before the current one full, the current one by its ticked
 * zones, the later ones empty. Without an act (no log yet) every ring is empty.
 */
export function actRings(act: number | null, zones: ZoneView[], acts: number = ACTS): ActRing[] {
  const total = markable(zones).length;
  return Array.from({ length: acts }, (_, i) => {
    const n = i + 1;
    if (act === null || n > act) return { act: n, fraction: 0, current: false };
    if (n < act) return { act: n, fraction: 1, current: false };
    return { act: n, fraction: total === 0 ? 0 : doneCount(zones) / total, current: true };
  });
}

/** Index of the zone the player is in, else -1. */
export function currentIndex(zones: ZoneView[]): number {
  return zones.findIndex((z) => z.current);
}

/**
 * The zones still ahead: after the current one (or, outside the act's zones, after the last
 * ticked one), not ticked, not towns. `limit` of them.
 */
export function nextZones(zones: ZoneView[], limit: number = NEXT_ZONES): ZoneView[] {
  let from = currentIndex(zones);
  if (from < 0) {
    from = -1;
    zones.forEach((z, i) => {
      if (z.checked) from = i;
    });
  }
  return zones.slice(from + 1).filter((z) => !z.town && !z.checked && !z.current).slice(0, limit);
}

/** The ticked zones (the "N feitas" list, collapsed by default). */
export function doneZones(zones: ZoneView[]): ZoneView[] {
  return markable(zones).filter((z) => z.checked && !z.current);
}

/** Zones neither done, current, nor among the next ones: the "+N" list. */
export function laterZones(zones: ZoneView[], limit: number = NEXT_ZONES): ZoneView[] {
  const next = new Set(nextZones(zones, limit).map((z) => z.area));
  return markable(zones).filter((z) => !z.checked && !z.current && !next.has(z.area));
}

/**
 * The campaign is behind the player: they are in a map or endgame content, or every zone of
 * the last act is ticked. The Guia tab then opens on "Níveis da build".
 */
export function campaignOver(campaign: Campaign | null | undefined, acts: number = ACTS): boolean {
  if (!campaign) return false;
  const kind = campaign.place?.kind;
  if ((kind === "map" || kind === "content") && currentIndex(campaign.zones) < 0) return true;
  const zones = markable(campaign.zones);
  return campaign.act === acts && zones.length > 0 && zones.every((z) => z.checked);
}
