/**
 * The mini HUD's words (`src/Hud.svelte`, change `mini-hud`), shared with the overlay's
 * live region so a screen reader hears the same summary when the overlay is open.
 */
import { t, type MessageKey } from "./i18n/index.svelte";
import { fmtNum, short } from "./moneyStore.svelte";
import type { GearTrend } from "./domain";
import { promptLines } from "./activeGuide";
import type { HudAmount, HudToast, HudView, QuoteSource } from "./types";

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
};

export const TREND_KEYS: Record<GearTrend, MessageKey> = {
  upgrade: "hud.trend.upgrade",
  same: "hud.trend.same",
  worse: "hud.trend.worse",
};

export const TREND_GLYPH: Record<GearTrend, string> = { upgrade: "↑", same: "=", worse: "↓" };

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

const money = (a: HudAmount) => `${fmtNum(a.amount)} ${short(a.unit)}`;

/** One line for screen readers: name, arrow, price (or that it is loading). */
export function summary(view: HudView): string {
  if (view.kind === "toast") return t(TOAST_KEYS[view.toast]);
  if (view.kind === "inventory") return t("hud.inventory", { count: view.cells.length });
  if (view.kind === "guide") return promptLines(view.prompt).join(". ");
  if (view.kind === "calibrate") return t(view.step === 0 ? "hud.calibrate.first" : "hud.calibrate.last");
  const parts = [view.name];
  if (view.verdict) parts.push(t(TREND_KEYS[view.verdict.trend]));
  if (view.loading) parts.push(t("hud.loading"));
  else if (view.price) {
    parts.push(`${money(view.price.each)} (${sourceName(view.price.source)})`);
    if (view.price.stack && view.price.total) {
      parts.push(t("hud.stackTotal", { count: view.price.stack, total: money(view.price.total) }));
    }
  }
  return parts.join(" · ");
}
