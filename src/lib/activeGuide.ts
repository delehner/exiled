/**
 * The active guide (change `active-guide`): the prompts `guide::active` makes from the game
 * log, worded in the overlay's language for the mini HUD's pill (`GuidePill.svelte`), and
 * the campaign step the Guide tab shows (`CampaignStep.svelte`).
 */
import { i18n, t, type MessageKey } from "./i18n/index.svelte";

export type Gift =
  | "skill_gem"
  | "support_gem"
  | "spirit_gem"
  | "passive_points"
  | "weapon_set_points"
  | "spirit"
  | "life"
  | "mana"
  | "resistance"
  | "attributes"
  | "charm"
  | "flask"
  | "item";

/** `guide::active::Task`. */
export type GuideTask =
  | { kind: "boss"; name: string }
  | { kind: "talk"; npc: string }
  | { kind: "item"; name: string }
  | { kind: "reward"; npc: string; gift: Gift | null };

export type Layout = "linear" | "open" | "maze" | "circular" | "corridors" | "islands";
export type Mechanic =
  | "breach"
  | "delirium"
  | "expedition"
  | "ritual"
  | "abyss"
  | "sekhemas"
  | "chaos"
  | "citadel"
  | "pinnacle"
  | "tower"
  | "unique_map";

/** `guide::active::Body`. */
export type PromptBody =
  | { kind: "zone"; area: string; act: number; task: GuideTask | null; waypoint: boolean; next: string | null }
  | { kind: "town"; area: string; next: string | null }
  | { kind: "level_up"; level: number; points: number; gems: string[] }
  | { kind: "trial"; area: string }
  | { kind: "reward"; npc: string; gift: Gift | null }
  | { kind: "skipped_side"; from: string; side: string }
  | { kind: "waypoint"; area: string }
  | { kind: "passives"; points: number }
  | {
      kind: "map";
      area: string;
      layout: Layout | null;
      boss: string | null;
      like: string | null;
      tip: Record<string, string>;
    }
  | { kind: "content"; area: string; mechanic: Mechanic };

/** `guide::active::Prompt`. */
export interface GuidePrompt {
  key: string;
  category: "zone" | "level" | "reminder" | "map";
  /** "See in the guide" opens the overlay on the Guide tab. */
  guide: boolean;
  body: PromptBody;
}

/** `guide::active::ZoneView`. */
export interface ZoneView {
  area: string;
  town: boolean;
  side: boolean;
  waypoint: boolean;
  current: boolean;
  done: boolean;
  visited: boolean;
  tasks: { task: GuideTask; done: boolean }[];
}

/** `active_guide::GuideState` (`get_active_guide`, `active-guide` event). */
export interface GuideState {
  active: boolean;
  campaign: {
    act: number | null;
    area: string | null;
    zones: ZoneView[];
    level: number | null;
    class: string | null;
    passives_pending: number;
    trial: string | null;
    /** Prompts shown and still pending, newest first. */
    open: GuidePrompt[];
  };
}

export const GIFT_KEYS: Record<Gift, MessageKey> = {
  skill_gem: "activeGuide.gift.skillGem",
  support_gem: "activeGuide.gift.supportGem",
  spirit_gem: "activeGuide.gift.spiritGem",
  passive_points: "activeGuide.gift.passivePoints",
  weapon_set_points: "activeGuide.gift.weaponSetPoints",
  spirit: "activeGuide.gift.spirit",
  life: "activeGuide.gift.life",
  mana: "activeGuide.gift.mana",
  resistance: "activeGuide.gift.resistance",
  attributes: "activeGuide.gift.attributes",
  charm: "activeGuide.gift.charm",
  flask: "activeGuide.gift.flask",
  item: "activeGuide.gift.item",
};

export const LAYOUT_KEYS: Record<Layout, MessageKey> = {
  linear: "activeGuide.layout.linear",
  open: "activeGuide.layout.open",
  maze: "activeGuide.layout.maze",
  circular: "activeGuide.layout.circular",
  corridors: "activeGuide.layout.corridors",
  islands: "activeGuide.layout.islands",
};

export const MECHANIC_KEYS: Record<Mechanic, MessageKey> = {
  breach: "activeGuide.content.breach",
  delirium: "activeGuide.content.delirium",
  expedition: "activeGuide.content.expedition",
  ritual: "activeGuide.content.ritual",
  abyss: "activeGuide.content.abyss",
  sekhemas: "activeGuide.content.sekhemas",
  chaos: "activeGuide.content.chaos",
  citadel: "activeGuide.content.citadel",
  pinnacle: "activeGuide.content.pinnacle",
  tower: "activeGuide.content.tower",
  unique_map: "activeGuide.content.uniqueMap",
};

/** One objective in words ("Defeat The Devourer"). */
export function taskText(task: GuideTask): string {
  switch (task.kind) {
    case "boss":
      return t("activeGuide.task.boss", { name: task.name });
    case "talk":
      return t("activeGuide.task.talk", { npc: task.npc });
    case "item":
      return t("activeGuide.task.item", { name: task.name });
    case "reward":
      return task.gift
        ? t("activeGuide.task.rewardGift", { npc: task.npc, gift: t(GIFT_KEYS[task.gift]) })
        : t("activeGuide.task.reward", { npc: task.npc });
  }
}

/** "Act 2", or "Interlude" for the interludes (act 6 in the data). */
export function actName(act: number): string {
  return act >= 6 ? t("activeGuide.interlude") : t("activeGuide.act", { act });
}

/** The map tip in the overlay's language, else English. */
export function tipFor(tip: Record<string, string>): string | null {
  return tip[i18n.locale] ?? tip.en ?? null;
}

/** A boss name without its title ("Meltwax, Mockery of Faith" → "Meltwax"), for the pill. */
export function shortName(name: string): string {
  return name.split(",")[0].trim();
}

/** The pill's text: one line, or two for a map's notes. */
export function promptLines(prompt: GuidePrompt): string[] {
  const b = prompt.body;
  switch (b.kind) {
    case "zone": {
      const parts = [b.task ? `${b.area}: ${taskText(b.task)}` : b.area];
      if (b.waypoint) parts.push(t("activeGuide.zone.waypoint"));
      if (b.next) parts.push(t("activeGuide.zone.next", { next: b.next }));
      return [parts.join(" · ")];
    }
    case "town":
      return [b.next ? t("activeGuide.town.next", { next: b.next }) : t("activeGuide.town.done", { area: b.area })];
    case "level_up": {
      const parts = [t("activeGuide.level", { level: b.level, count: b.points })];
      if (b.gems.length > 0) parts.push(t("activeGuide.level.gems", { gems: b.gems.join(", ") }));
      return [parts.join(" · ")];
    }
    case "trial":
      return [t("activeGuide.trial", { area: b.area })];
    case "reward":
      return [
        b.gift
          ? t("activeGuide.reward.gift", { npc: b.npc, gift: t(GIFT_KEYS[b.gift]) })
          : t("activeGuide.reward", { npc: b.npc }),
      ];
    case "skipped_side":
      return [t("activeGuide.side", { side: b.side, from: b.from })];
    case "waypoint":
      return [t("activeGuide.waypoint", { area: b.area })];
    case "passives":
      return [t("activeGuide.passives", { count: b.points })];
    case "map": {
      const first = [b.area];
      if (b.layout) first.push(t(LAYOUT_KEYS[b.layout]));
      if (b.boss) {
        const boss = shortName(b.boss);
        first.push(b.like ? t("activeGuide.map.bossLike", { boss, like: shortName(b.like) }) : t("activeGuide.map.boss", { boss }));
      }
      const tip = tipFor(b.tip);
      return tip ? [first.join(" · "), tip] : [first.join(" · ")];
    }
    case "content":
      return [`${b.area}: ${t(MECHANIC_KEYS[b.mechanic])}`];
  }
}
