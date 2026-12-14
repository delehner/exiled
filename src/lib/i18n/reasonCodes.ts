// Backend reasons that reach the overlay as English text without a code (`no_price`'s "No price
// data for this item yet", a build cost tier's `reason`, which is `pricing::Error`'s Display or a
// fixed text): matched here to a catalog code, so the player reads them in their language
// (R-UI-003). Pure, tested in reasonCodes.test.mjs against the Rust texts.

export interface ReasonCode {
  code: string;
  params: Record<string, string>;
}

/** The English text (a `pricing::Error` Display or a fixed reason) → `error.<code>`, with the
 * parts in braces as params. Order matters only for overlapping texts (none today). */
const REASONS: [RegExp, string, string[]][] = [
  [/^No price data for this item yet$/, "no_price_data", []],
  [/^poe2scout is unavailable$/, "scout_down", []],
  [/^not priced$/, "not_priced", []],
  [/^no league is selected, and there is not just one current league \(two leagues running, or the league list unavailable\); select the league in Settings$/, "no_league", []],
  [/^poe2scout has no prices for the league "(.*)" yet, which is normal in the first hours of a league; try again later or check the league in Settings$/, "league_not_found", ["league"]],
  [/^poe2scout is unavailable right now \((.*)\); currency and unique prices come back when it answers again$/, "scout_unavailable", ["detail"]],
  [/^the trade site is unavailable right now \((.*)\); try again in a few minutes$/, "trade_unavailable", ["detail"]],
  [/^the trade site does not know the league "(.*)" \(yet\); check the league in Settings$/, "trade_unknown_league", ["league"]],
  [/^this item is not priced by the trade search$/, "not_tradeable", []],
  [/^none of the item's mods match a trade stat$/, "no_matching_mods", []],
  [/^no listings found on trade for this item$/, "no_listings", []],
  [/^trade listings use currencies that can't be converted$/, "no_convertible_listings", []],
  [/^trade rate limit reached; try again in (\d+)s$/, "rate_limited", ["wait"]],
  [/^trade API unavailable after a failed request; try again in (\d+)s$/, "cooldown", ["wait"]],
  [/^the trade API asks for a login; exiled never logs in, so rare prices are unavailable$/, "login_required", []],
  [/^the trade API refused the request \(HTTP (\d+)\)$/, "refused", ["status"]],
  [/^the trade API rejected the search: (.*)$/, "rejected", ["detail"]],
  [/^invalid search filters: (.*)$/, "invalid_filters", ["detail"]],
];

/** The code of an English backend reason, or null when it is not one we know (shown as is). */
export function reasonCode(message: string): ReasonCode | null {
  for (const [re, code, names] of REASONS) {
    const m = re.exec(message);
    if (!m) continue;
    const params: Record<string, string> = {};
    names.forEach((n, i) => (params[n] = m[i + 1]));
    return { code, params };
  }
  return null;
}
