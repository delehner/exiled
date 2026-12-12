import { t } from "./i18n/index.svelte";
import { reasonText } from "./i18n/errors";
import { LISTINGS_EXPIRED, type SearchError } from "./types";

/** What a failed command of the trade search says, in the overlay's language, and how long to wait. */
export function describeSearchError(e: unknown): { text: string | null; waitSecs: number; noListings: boolean } {
  const err = e as Partial<SearchError> | string;
  if (typeof err === "object" && err !== null && typeof err.message === "string") {
    const waitSecs = typeof err.wait_secs === "number" ? err.wait_secs : 0;
    if (err.no_listings) return { text: null, waitSecs, noListings: true };
    let text: string | null;
    if (err.message === "trade_disabled") text = t("trade.off");
    else if (err.message === LISTINGS_EXPIRED) text = t("hub.listings.expired");
    else text = waitSecs > 0 ? null : reasonText(err.message, err.code);
    return { text, waitSecs, noListings: false };
  }
  return { text: String(err), waitSecs: 0, noListings: false };
}
