/**
 * The mini HUD's words (`src/Hud.svelte`, change `mini-hud`), shared with the overlay's
 * live region so a screen reader hears the same summary when the overlay is open.
 */
import { formatNumber, t, type MessageKey } from "./i18n/index.svelte";
import { fmtNum, short } from "./moneyStore.svelte";
import type { GearTrend } from "./domain";
import { promptLines } from "./activeGuide";
import type { HudAmount, HudIcon, HudPickChoice, HudToast, HudView, QuoteSource } from "./types";
import type { LucideName } from "./ui/lucide";
import type { HighlightKind } from "./activeGuide";

export const TOAST_KEYS: Record<HudToast, MessageKey> = {
  filled: "hud.toast.filled",
  no_build: "hud.toast.noBuild",
  empty: "hud.toast.empty",
  failed: "hud.toast.failed",
  busy: "hud.toast.busy",
  not_game: "hud.toast.notGame",
  not_an_item: "app.price.notAnItem.short",
  calibrated: "hud.toast.calibrated",
  open_inventory: "settings.inventoryCalibrate.waiting",
  values_on: "hud.toast.valuesOn",
  values_off: "hud.toast.valuesOff",
  guide_off: "hud.toast.guideOff",
  guide_nothing: "hud.toast.guideNothing",
};

/** The icon before a toast's words (Lucide, the v2 icons; change overlay-ia-personagem-hub). */
export function toastIcon(toast: HudToast): LucideName {
  if (toast === "filled" || toast === "calibrated") return "circle-check";
  if (toast === "open_inventory") return "arrow-right";
  if (toast === "values_on") return "eye";
  if (toast === "values_off") return "eye-off";
  return "triangle-alert";
}

export const TREND_KEYS: Record<GearTrend, MessageKey> = {
  upgrade: "hud.trend.upgrade",
  same: "hud.trend.same",
  worse: "hud.trend.worse",
};

/** The gear arrow of the pill and the inventory icons. */
export const TREND_ICON: Record<GearTrend, LucideName> = { upgrade: "trending-up", same: "equal", worse: "trending-down" };

/** The icon of each kind of zone highlight in the guide window (in place of the old text glyphs). */
export const HIGHLIGHT_ICON: Record<HighlightKind, LucideName> = {
  boss: "skull",
  quest: "list-checks",
  item: "package",
  reward: "star",
  trial: "flag",
  waypoint: "diamond",
  exit: "arrow-right",
  side: "door-open",
  npc: "message-square",
  loot: "coins",
  mechanic: "settings",
  danger: "triangle-alert",
  layout: "map",
  content: "sparkles",
};

/** The price source's name, as the item view's chip says it. */
export function sourceName(source: QuoteSource): string {
  switch (source) {
    case "trade":
      return t("quote.tradeSite");
    case "pin":
      return t("quote.pinSource");
    default:
      return source;
  }
}

/**
 * A price as short as the pill and the inventory icons need: two decimals below 1, one
 * (dropped when zero) below 10, whole numbers below 1000, then compact (1.2K).
 */
export function shortAmount(n: number): string {
  const a = Math.abs(n);
  if (a >= 1000) return formatNumber(n, { notation: "compact", maximumFractionDigits: 1 });
  return formatNumber(n, { maximumFractionDigits: a >= 10 ? 0 : a >= 1 ? 1 : 2 });
}

const money = (a: HudAmount) => `${fmtNum(a.amount)} ${short(a.unit)}`;

/** One inventory icon's tooltip: its arrow and price (or that it has none). */
export function iconSummary(icon: HudIcon): string {
  const parts: string[] = [];
  if (icon.trend) parts.push(t(TREND_KEYS[icon.trend]));
  parts.push(icon.price ? money(icon.price) : t("hud.noPrice"));
  return parts.join(" · ");
}

/** One line for screen readers and the pill's tooltip: name, arrow, full price with its
 * source (or that it is loading, or that there is none) and a stack's total. */
/** One choice of the in-game "which character?" question, as read out and in its tooltip. */
export function pickChoiceLabel(c: HudPickChoice): string {
  const parts = [c.name, c.class];
  if (c.level) parts.push(t("hud.pick.level", { level: c.level }));
  if (c.here) parts.push(t("hud.pick.here"));
  return parts.filter(Boolean).join(" · ");
}

export function summary(view: HudView): string {
  if (view.kind === "toast") return t(TOAST_KEYS[view.toast]);
  if (view.kind === "inventory") {
    const icons = t("hud.inventory", { count: view.icons.length });
    return view.notice ? `${t(TOAST_KEYS[view.notice])} · ${icons}` : icons;
  }
  if (view.kind === "guide") return promptLines(view.prompt).filter(Boolean).join(". ");
  if (view.kind === "calibrate") return t(view.step === 0 ? "hud.calibrate.first" : "hud.calibrate.last");
  if (view.kind === "pick") return t("hud.pick.title");
  const parts = [view.name];
  if (view.verdict) parts.push(t(TREND_KEYS[view.verdict.trend]));
  if (view.loading) parts.push(t("hud.loading"));
  else if (view.price) {
    parts.push(`${money(view.price.each)} (${sourceName(view.price.source)})`);
    if (view.price.stack && view.price.total) {
      parts.push(t("hud.stackTotal", { count: view.price.stack, total: money(view.price.total) }));
    }
  } else parts.push(t("hud.noPrice"));
  return parts.join(" · ");
}
