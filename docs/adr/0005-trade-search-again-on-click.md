# 0005. Trade search again with edited filters, on click only

- Status: accepted
- Date: 2026-11-30

## Context

Denilson asked (2026-11-30) to select and change the mod values of a checked item, to compare its price with a slightly different item; until now the trade search was fixed to the item's values. [ADR 0002](0002-trade-api-optional.md) allows one search and one fetch per key press. The GGG policy limits clipboard and screen reads to once per manual key press and asks for one server action per player action; a search fired while typing would break that spirit.

## Decision

1. **Editable filters.** A trade quote carries the filters its search used (`pricing::TradeFilters`): each pseudo total and matched stat with include/exclude and min/max, prefilled with the default search (item value ± the range setting), plus item level, quality and corrupted, off by default. Category, rarity and base type stay fixed by the item.
2. **Search again only on an explicit click.** The "Search again" button runs one search and one fetch, through the same rate limiter and result cache as Alt+D (ADR 0002, decision 4). Nothing is searched on input, focus or a timer; no debounce, no retries. While rate-limited the button shows the wait and stays disabled; the backend also refuses a second search while one is running.
3. **No clipboard read and no stat list download** for a search again: the filters already carry the trade stat ids. The filters coming back from the UI are validated (stat id shape, finite bounds, min ≤ max on included stats, known category, at most 64 stats, something to search on) before they become a request. The default search from Alt+D is not held to these rules: stat ids that would fail them are dropped when the stat list loads, so their lines show as "not searched" instead of failing the check.
4. **Focus.** Alt+D still shows the overlay without taking focus. Editing needs a click on the overlay (click-through off), which gives it keyboard focus until the player clicks the game again.

## Consequences

- The trade API sees more searches per item when the player compares variants, each one a deliberate click under the same limits as the hotkey.
- Item level and quality go in `type_filters` and corrupted in `misc_filters`, as the PoE 2 trade site lays them out; the API is undocumented (ADR 0002), so a change there breaks these filters first.
