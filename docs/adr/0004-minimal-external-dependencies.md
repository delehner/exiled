# 0004. Minimal external dependencies; no Craft of Exile

- Status: accepted
- Date: 2026-11-30

## Context

Every crate, npm package and external service is code or data we don't control: it can break with a league, change its terms, disappear, or become a supply-chain risk in an app that reads the clipboard and talks to the internet. The plan listed Craft of Exile as the source of mod weights (section 7) and pyoe2-craftpath as a crafting engine to evaluate. Craft of Exile's weights have no public license, and pyoe2-craftpath is stale on the published line (research in PR #16). Denilson decided (2026-11-30): remove as many dependencies as possible, eliminate Craft of Exile, the fewer dependencies the better.

## Decision

1. **Dependencies only when they pay their way.** A crate, npm package or external service enters only if writing and maintaining the same thing ourselves would cost more, or would be less safe (TLS, HTTP, crypto, signing, the Tauri shell itself). Small helpers that `std`, the platform or a few lines of our own code cover are not added.
2. **Craft of Exile is not used at all:** no data, no weights, no scraping, no links as a source, not even as a fallback.
3. **Crafting probabilities come from our own data.** Game data (bases, mods, tiers, mod groups, from the game files as published by RePoE/PoE2DB) plus a uniform weight within each mod group, always labelled as an estimate in the UI, and deterministic steps wherever the outcome doesn't depend on a roll. Data lives in `data/`, versioned by league (ADR 0001).
4. **pyoe2-craftpath is not a dependency.** It may be read as a reference for algorithms; the engine is ours.
5. **poe2scout is the single source of aggregated prices** (currency and uniques): public API, identifiable `User-Agent` with contact (ADR 0002). poe.ninja and other aggregators are not used; one source is one integration to maintain and one set of terms to follow. The trade API for rares stays optional and off by default (ADR 0002).
6. **Every new dependency is justified in its PR:** what it does, why our own code or an existing dependency isn't enough, its license, maintenance state and how much it adds to the tree. Removing one needs no justification beyond keeping the checks green.
7. **The current list and its audit live in [`docs/dependencies.md`](../dependencies.md),** updated in the same PR that adds, removes or replaces a dependency.

## Consequences

- Crafting estimates are coarser than community weights: uniform within a group is wrong for rare mods. The UI shows ranges and says so; precision improves only through our own data (game files, our own observations), never by copying a third-party dataset.
- Some features take longer to build than wiring a library in. Accepted.
- Dependencies that Tauri or reqwest already bring in (for example `regex`, `thiserror`, `log`, `tokio`) cost nothing extra in the shipped app; replacing them is not a priority, but they still count as direct dependencies in the audit.
- If Craft of Exile's author ever grants written permission to use the weights, that is a new ADR replacing point 2.
