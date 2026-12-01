# 0011. poe.ninja prices stackables, directly from the app

- Status: accepted (Denilson, 2026-12-01). Replaces point 5 of [ADR 0004](0004-minimal-external-dependencies.md) (poe2scout as the single aggregated source).

## Context

poe2scout's price for stackables lags the in-game Currency Exchange: Omen of Amelioration was 41 ex there while the exchange showed 20 ex (Runes of Aldur). The official trade exchange has no live listings for it, and the in-game exchange has no public API. poe.ninja's documented economy API (https://poe.ninja/docs/api, the "supported public surface") follows the exchange. A backend cache on our site was rejected: it would congest the server.

## Decision

- The app asks poe.ninja itself for exchange-traded stackables (`crates/pricing/src/ninja.rs`): one request per category, at most every 30 minutes (poe2 lists refresh about hourly), only while a stackable is priced, never in the background. Descriptive ASCII User-Agent without an email.
- Cached in memory by the league selected in Settings. A league poe.ninja does not list has no poe.ninja price; it is never replaced by another league.
- When poe.ninja cannot be reached (connect failure or timeout; some ISPs block it), it is left alone for 30 minutes and poe2scout answers, labelled "estimativa", with a hint that a VPN or Cloudflare WARP fixes it.
- A price the player typed for an item in a league ("seu preço") wins over every source; it stays on the machine.
- poe2scout stays the source for uniques, gems and everything poe.ninja does not list.

## Consequences

- One more external service and its terms: the docs say misbehaving or excessive clients are blocked and ask desktop apps to prefer a caching proxy; we keep the request volume low and cache for 30 minutes.
- The first stackable price after each refresh costs 13 sequential requests (a few seconds).

## Update (2026-12-01)

The pause after a connect failure is 1 minute, not 30, and is never saved to disk, so turning on a VPN or WARP works on the next click. Failures are logged in `exiled.log` (`poe.ninja <category>: ...`).

## Update (2026-12-01): the Exalted Orb pair

The overview prices every item against the Divine Orb; converted at the divine rate it can be far from the in-game ratio. Omen of Amelioration (Runes of Aldur): 0.2241 div × 487.9 = 109 ex from the overview, while the game showed 50 ex : 1 and poe.ninja's own Exalted Orb pair traded at 45.86 ex. The item being priced now also gets its details (`/poe2/api/economy/exchange/current/details?league=&type=<category>&id=<detailsId>`): one request per check, only for that item, cached 30 minutes per item and league (a failed answer for 1 minute), capped at 4 s. The Exalted Orb pair's rate is used when at least one unit's worth traded in it (pair volume in divine ÷ the item's divine price ≥ 1); otherwise the divine overview price at the divine rate, as before. The source line says which pair the price came from ("poe.ninja (Exalted pair)" / "poe.ninja (via Divine)"). Still no server of ours: the app asks poe.ninja directly.
