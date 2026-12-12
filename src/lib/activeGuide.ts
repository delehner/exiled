/**
 * The active guide (change `active-guide`): the prompts `guide::active` makes from the game
 * log, worded in the overlay's language for the mini HUD's pill (`GuidePill.svelte`), and
 * the campaign view the Guide tab shows (`guide/Campaign.svelte`).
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

/** `guide::active::HighlightKind`. */
export type HighlightKind =
  | "boss"
  | "quest"
  | "item"
  | "reward"
  | "trial"
  | "waypoint"
  | "exit"
  | "side"
  | "npc"
  | "loot"
  | "mechanic"
  | "danger"
  | "layout"
  | "content";

/** `guide::active::HighlightView`: one thing worth knowing about a place. */
export interface HighlightView {
  id: string;
  kind: HighlightKind;
  /** 1 is the most important. */
  priority: number;
  /** Per overlay language; `en` always. */
  text: Record<string, string>;
  /** Done from the log or ticked in the Guide tab. */
  done: boolean;
}

/** `guide::active::Prompt`. */
export interface GuidePrompt {
  key: string;
  category: "zone" | "level" | "reminder" | "map";
  /** "See in the guide" opens the overlay on the Guide tab. */
  guide: boolean;
  body: PromptBody;
  /** A place's highlights, not done first, then by priority (empty for other prompts). */
  highlights: HighlightView[];
}

/** `guide::active::PlaceView`: the place the player is in, for the Guide tab's card. */
export interface PlaceView {
  area: string;
  kind: "zone" | "town" | "map" | "content";
  highlights: HighlightView[];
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
  /** The player's ✓ on the zone (change guide-window). */
  checked: boolean;
  tasks: { task: GuideTask; done: boolean }[];
  /** Its to-dos, tickable from the Guide tab. */
  highlights: HighlightView[];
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
    /** The zone, map or content area the player is in, with every highlight. */
    place: PlaceView | null;
    /** A confirmed character owns the marks; without one the tab cannot check anything. */
    character_known: boolean;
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

/** Highlights the pill shows before its "+N". */
export const PILL_ROWS = 3;

/** The small glyph the pill and the Guide tab draw before a highlight, per kind. */
export const HIGHLIGHT_GLYPH: Record<HighlightKind, string> = {
  boss: "☠",
  quest: "!",
  item: "◆",
  reward: "★",
  trial: "⚑",
  waypoint: "◈",
  exit: "→",
  side: "↳",
  npc: "☺",
  loot: "¤",
  mechanic: "⚙",
  danger: "⚠",
  layout: "▦",
  content: "✦",
};

export const HIGHLIGHT_KEYS: Record<HighlightKind, MessageKey> = {
  boss: "activeGuide.kind.boss",
  quest: "activeGuide.kind.quest",
  item: "activeGuide.kind.item",
  reward: "activeGuide.kind.reward",
  trial: "activeGuide.kind.trial",
  waypoint: "activeGuide.kind.waypoint",
  exit: "activeGuide.kind.exit",
  side: "activeGuide.kind.side",
  npc: "activeGuide.kind.npc",
  loot: "activeGuide.kind.loot",
  mechanic: "activeGuide.kind.mechanic",
  danger: "activeGuide.kind.danger",
  layout: "activeGuide.kind.layout",
  content: "activeGuide.kind.content",
};

/** A highlight in the overlay's language, else English (the data has en and pt-BR always). */
export function highlightText(h: HighlightView, locale: string = i18n.locale): string {
  return h.text[locale] ?? h.text.en ?? "";
}

/** The pill's rows: the first `PILL_ROWS` and how many more the "+N" opens. */
export function pillRows(highlights: HighlightView[]): { shown: HighlightView[]; more: HighlightView[] } {
  return { shown: highlights.slice(0, PILL_ROWS), more: highlights.slice(PILL_ROWS) };
}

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

/** "Act 2". PoE 2 1.0 replaced the interludes with Acts 5 and 6: every act is a real act. */
export function actName(act: number): string {
  return t("activeGuide.act", { act });
}

/** The map tip in the overlay's language, else English. */
export function tipFor(tip: Record<string, string>): string | null {
  return tip[i18n.locale] ?? tip.en ?? null;
}

/** A boss name without its title ("Meltwax, Mockery of Faith" → "Meltwax"), for the pill. */
export function shortName(name: string): string {
  return name.split(",")[0].trim();
}

/**
 * A prompt as the pill draws it, the same two lines for every kind (the map pill's
 * layout): `[title, detail]`, the title bright ("<place or subject> · <key facts>"), the
 * detail muted (what to do, a tip). The detail is "" when there is none (the pill keeps
 * its height).
 */
export function promptLines(prompt: GuidePrompt): [string, string] {
  const b = prompt.body;
  const join = (parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(" · ");
  switch (b.kind) {
    case "zone":
      return [
        join([b.area, b.waypoint && t("activeGuide.zone.waypoint")]),
        [b.task ? taskText(b.task) : "", b.next ? t("activeGuide.zone.next", { next: b.next }) : ""].filter(Boolean).join(" "),
      ];
    case "town":
      return [b.area, b.next ? t("activeGuide.town.next", { next: b.next }) : t("activeGuide.town.behind")];
    case "level_up":
      return [
        t("activeGuide.level.title", { level: b.level }),
        join([
          b.points > 0 && t("activeGuide.passives", { count: b.points }),
          b.gems.length > 0 && t("activeGuide.level.gems", { gems: b.gems.join(", ") }),
        ]),
      ];
    case "trial":
      return [t("activeGuide.trial.title"), b.area];
    case "reward":
      return [t("activeGuide.reward.title"), join([t("activeGuide.reward.talk", { npc: b.npc }), b.gift && t(GIFT_KEYS[b.gift])])];
    case "skipped_side":
      return [join([b.side, t("activeGuide.side.title")]), t("activeGuide.side.from", { from: b.from })];
    case "waypoint":
      return [join([b.area, t("activeGuide.zone.waypoint")]), t("activeGuide.waypoint.hint")];
    case "passives":
      return [t("activeGuide.passives.title"), t("activeGuide.passives", { count: b.points })];
    case "map": {
      const boss = b.boss
        ? b.like
          ? t("activeGuide.map.bossLike", { boss: shortName(b.boss), like: shortName(b.like) })
          : t("activeGuide.map.boss", { boss: shortName(b.boss) })
        : null;
      return [join([b.area, b.layout && t(LAYOUT_KEYS[b.layout]), boss]), tipFor(b.tip) ?? ""];
    }
    case "content":
      return [b.area, t(MECHANIC_KEYS[b.mechanic])];
  }
}
