# 0002. Trade API for rare items: optional, off by default, isolated

- Status: accepted
- Date: 2026-11-29

## Context

Aggregators (poe2scout) price currency and uniques, but not rares: a rare's price depends on its mods, and only live listings answer that. The PoE 2 trade site's API (`/api/trade2`) has them, but it is not documented as a public API, and the GGG policy forbids reverse-engineered endpoints. The plan (section 3) allows it only as an optional, isolated, rate-limited source. Denilson decided it enters on those terms.

## Decision

1. **Optional, off by default.** A setting (`trade_enabled`, default `false`) gates every trade call. With it off, normal/magic/rare checks answer `trade_disabled` and nothing is sent. Turning it off is the kill switch.
2. **Isolated.** The trade client lives in `crates/pricing/src/trade/` behind the `RarePriceSource` trait; the rest of the crate and the app only see the trait and `Pricer::price_rare`. Removing it touches one constructor.
3. **One search and one fetch per key press,** never more, no retries. The fetch returns at most 10 listings per call, so a quote uses at most the 10 cheapest.
4. **Rate limit on our side.** Limits and usage are read from `X-Rate-Limit-Rules`, `X-Rate-Limit-<rule>`, `X-Rate-Limit-<rule>-State` and `Retry-After`. If a search plus fetch would exceed any rule, or a penalty is active, we refuse locally with a clear message instead of sending. A failed stat-list download is not retried for a minute. Results are cached per (league, query, listing count) for 5 minutes.
5. **No credentials.** No `POESESSID`, no cookies (the HTTP client has no cookie store), no account. If the API starts requiring a login, the check reports it; we don't work around it.
6. **Identifiable User-Agent:** `exiled/<version> (+https://exiled.denilsonlehner.com)`, also used for poe2scout. The site is the public contact point while the repository is private.
7. **Only for normal, magic and rare items.** Currency and uniques stay on poe2scout. Mod lines are matched to the public `data/stats` list (fetched once a day at most); lines without a match are skipped and shown to the player.

## Consequences

- The endpoint is undocumented: it can change, break the parser, or be disallowed at any time. The fallback is the setting off; nothing else depends on it.
- Searches are approximate (±% per mod, pseudo totals for resistances, life, mana and attributes, category instead of exact base). Prices are a guide, not an appraisal.
- Players who press the hotkey quickly see "try again in Ns" instead of a price: by design.
- If GGG asks tools to stop using it, or reopens OAuth app registration with a trade scope, this ADR is revisited.
