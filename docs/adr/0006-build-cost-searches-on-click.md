# 0006. Build cost: N trade searches per click, one at a time, under the rate limiter

- Status: accepted
- Date: 2026-11-30

## Context

Phase 2 of the plan prices an imported Path of Building build: for each equipped slot, a trade search by the mods the build asks for, the median of the cheapest listings, in three tiers (budget, recommended, ideal). [ADR 0002](0002-trade-api-optional.md) allows one search and one fetch per key press, and [ADR 0005](0005-trade-search-again-on-click.md) one per "Search again" click. A build has around ten trade-priced slots, so one player action needs many searches. The GGG policy asks for one server action per player action and forbids hammering undocumented endpoints.

## Decision

1. **Only on an explicit click.** "Price this build" in the Build view is the only thing that starts trade searches for a build. Importing, opening the view, changing settings or a timer never do. The player sees, before clicking, that a build takes several searches and can take minutes.
2. **N searches per click, one at a time.** One click issues up to 3 searches plus 3 fetches per normal, magic or rare slot (one per tier; tiers with the same search are sent once), sent sequentially through the same client-side rate limiter as Alt+D (ADR 0002, decision 4). Before each search we wait until the limiter allows it, and the overlay shows the wait. A wait longer than 5 minutes stops the run instead.
3. **No retries; any refusal stops the run.** A 429, a cooldown, a login request, a 403 or a transport error ends the run: the remaining slots stay "not priced" and the player clicks again later. A tier without listings is marked and the run goes on.
4. **Cancellable.** Cancel stops before the next search; the search in flight finishes. One run at a time; importing or removing a build is refused while one runs.
5. **Cached.** Each tier's result is kept for 30 minutes per (league, search), so pricing the build again, or resuming a cancelled or stopped run, only searches what is missing. The last result is shown until the build changes.
6. **Trade pricing must be on.** With trade pricing off (the default), the click prices uniques only, from poe2scout, and sends nothing to the trade API. Uniques always use poe2scout, never trade.
7. **Price per tier:** the median of the 10 cheapest listings (one fetch returns at most 10; the plan's 10–20 is met at its lower end without a second fetch). The tier rules are in `crates/pricing/src/build_cost.rs` (`Tier`) and in `docs/install.md`.

## Consequences

- A build price sends tens of requests over a few minutes, always as one deliberate click, paced by the limits the server announces; the trade API sees the same pace as a player clicking "Search again" repeatedly at the allowed rate.
- A hotkey price check during a build price shares the limiter: it may be refused with "try again in Ns", and the build run then waits for its turn.
- Weapons and off-hands carry no item class in PoB's export; they are searched by exact base type, and their category is guessed from the base name. Jewels socketed in the tree are not priced yet.
- If GGG asks tools to stop using the trade API, ADR 0002's kill switch (trade off) turns this off too.
