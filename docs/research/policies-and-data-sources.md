# Policies and data sources (research, 2026-11-29)

Answers the open items of [`docs/plan.md`](../plan.md) section 10. Every claim cites a primary source; quotes are exact unless marked otherwise. Things that could not be confirmed are flagged **Unconfirmed**.

Pages were read on 2026-11-29. Policies change: re-check before each release.

## 1. GGG third-party policy: reading `Client.txt`

Source: GGG developer docs, policy section — https://www.pathofexile.com/developer/docs#policy

The page mentions logs exactly once, in the overlay rules:

> "Apps that use information sourced from the screen, the clipboard, or the game's logs must follow our overlay rules:"
>
> - "You may only read this information as long as the user is aware of what you are doing with that data."
> - "Reading from the screen or clipboard may only be performed once per manual key press."

The macro rules (which govern apps that send input to the game) say:

> "Automation of key-strokes (or other inputs) that affect the game in any way must follow our macro rules"
>
> - "Macros must be invoked manually by the user" (the page lists as not allowed "automated invocations such as but not limited to: timers, reacting to file changes", or reading the screen)
> - "Each macro invocation must have one set function (it cannot cycle between actions)."
> - "The resulting function may only perform one action that interacts with the game"

The string `Client.txt` does not appear on the page. The community macro guide (https://www.pathofexile.com/forum/view-thread/2077975, Jan 2018) says nothing about logs.

**Verdict: a continuous `log_watcher` (tailing `Client.txt`) is allowed, with conditions.**

- The once-per-key-press limit applies, verbatim, to "the screen or clipboard" only. For logs, the only rule is that "the user is aware of what you are doing with that data".
- "Reacting to file changes" is forbidden only as a trigger for a **macro**, i.e. input sent to the game. A watcher that only updates the overlay sends nothing to the game, so it is not a macro.
- Conditions for exiled:
  1. The watcher never triggers any game input (exiled sends none anyway; CLAUDE.md non-negotiables).
  2. The user is aware: off/on setting with a clear description of what is read (zone, level, deaths, whispers) and that nothing leaves the machine unless stated.
  3. Read-only: open the file with shared read access, never write, truncate or lock it ("no client file changes").
  4. Only show what the log already shows the player.
- Caveat: GGG does not certify tools; this is our reading of the text, not GGG approval. Keep the on-demand fallback (hotkey "refresh progress") cheap to add if GGG ever tightens the wording.

## 2. Price sources: poe2scout and poe.ninja

### poe2scout

- Repo: https://github.com/poe2scout/poe2scout — MIT license (covers the code; nothing is said about the data), last push 2026-10-23.
- README, verbatim:
  > "The public API is available at [api.poe2scout.com/swagger](https://api.poe2scout.com/swagger)."
  >
  > "New clients should use `api.poe2scout.com/*`."
  >
  > "Please include a `User-Agent` with contact information if you are making sustained use of the API."
  >
  > "POE2 Scout is an independent project and is not affiliated with or endorsed by Grinding Gear Games."
- No terms of use, rate limit or attribution rule is published (**Unconfirmed / none found**). Responses come through Cloudflare cache (`cf-cache-status: HIT`), with no rate-limit headers seen.
- Third-party use is evidently tolerated: it is a public, documented API and many tools consume it (`gh search repos poe2scout`).
- OpenAPI spec: `https://api.poe2scout.com/openapi/v1.json` (title `Poe2scout.Api | v1`). Endpoints relevant to exiled (realm `poe2`):
  - `GET /Realms` — realms; `poe2/poe2` is PoE 2.
  - `GET /{realm}/Leagues` — leagues with `IsCurrent`, divine/chaos prices, base currency (Exalted Orb). On 2026-11-29 the current league is **Forbidden Rites**.
  - `GET /{realm}/Leagues/{leagueName}/Currencies/ByCategory`, `/Currencies/{apiId}`
  - `GET /{realm}/Leagues/{leagueName}/Uniques/ByCategory`
  - `GET /{realm}/Leagues/{leagueName}/Items`, `/Items/{itemId}`, `/Items/Categories`, `/Items/{itemId}/History`, `/Items/PriceHistory`
  - `GET /{realm}/Leagues/{leagueName}/ExchangeSnapshot`, `/SnapshotPairs`, `/ReferenceCurrencies`
- exiled already complies: `crates/pricing/src/lib.rs` sends `User-Agent: exiled/<version> (+https://exiled.denilsonlehner.com)` and caches per league. Remaining courtesy: show "Prices: poe2scout" in the UI.

### poe.ninja

- API reference: https://poe.ninja/docs/api. **The page could not be fetched from this environment** (requests time out); the quotes below come from search-engine extracts of that page and are **not verified verbatim**:
  - the economy overview endpoints documented on the page are "the supported public surface" of the API, covering PoE 1 and PoE 2;
  - clients that misbehave or make excessive use "will be blocked";
  - no versioning and no SLA; breaking changes without notice.
- PoE 2 paths seen in third-party docs (e.g. https://github.com/Davenads/poeninjaAPI-2025): `https://poe.ninja/poe2/api/economy/...` (leagues, exchange overview). One third-party repo claims a limit of 12 requests / 5 minutes (**Unconfirmed**).
- No terms, attribution or User-Agent rule found (**Unconfirmed**).
- Decision (superseded by ADR 0011): poe2scout was the single price source. Revisit only after a human reads https://poe.ninja/docs/api in a browser.

## 3. GGG OAuth app registration

Source: https://www.pathofexile.com/developer/docs (application registration section), read 2026-11-29:

> "We are currently unable to process new applications."

**Still closed.** The same page requires, for any app that talks to the GGG API: "Any application that interacts with our API must set an identifiable User Agent header prefixed using the following format:" `User-Agent: OAuth {$clientId}/{$version} (contact: {$contact}) ...`, and warns "Exceeding these limits frequently will result in your application access being revoked." Re-check after the 1.0 launch (Dec 11, 2026).

## 4. Crafting engines and mod weights

### pyoe2-craftpath

- Crate: https://crates.io/crates/pyoe2-craftpath — latest **0.5.1 (2025-12-12)**, license **MIT** (all versions), 345 downloads. Repo: https://github.com/WladHD/pyoe2-craftpath (MIT, not archived, 17 stars).
- Maintenance: last commit on `main` 2025-12-12; a `dev-rework` branch has a commit on 2026-06-12 ("rerun Jupyter Notebook for version 0.6.0"), unreleased. Effectively dormant for ~11 months on the released line.
- Patch compatibility, README verbatim: "Built and tested for Path of Exile 2 on version `0.4.0`." It predates 0.5.0 (crafted/desecrated mod limits, Omen of Recombination removed, Alloys) and 1.0 (Reforging).
- As a Rust dependency: yes in principle — README: "You can either use the [API] to build your own extension as own Rust crate depending on `pyoe2-craftpath`"; `crate-type = ["cdylib", "rlib"]`. Caveats: default feature `python` pulls PyO3 (use `default-features = false`); always pulls `reqwest` (blocking), vendored OpenSSL, `clap`, `indicatif`, `ctrlc`; edition 2024. It downloads its data at runtime from Craft of Exile and poe.ninja.
- Desecration: "Desecration weights are unknown and are treated equally by the algorithm; all desecration weights = 1."
- Data source: "All affix weights are fetched from `craftofexile.com`", and the author thanks "CraftOfExile that permitted me to use their item data" (`https://www.craftofexile.com/json/poe2/main/poec_data.json`) — i.e. permission was granted to that author personally.
- Recommendation: study its algorithm (MIT, attribution) rather than depend on it; the released crate targets 0.4.0 and its dependency footprint is heavy for the overlay.

### Craft of Exile

- https://www.craftofexile.com/?game=poe2, /about, /weightings: **no terms of use, data licence, API or export documentation** found. Footer: "craftofexile.com is not affiliated with or endorsed by Grinding Gear Games".
- Weights are estimates — weightings page: recombinable bases via a method "using recombinators"; others: "The data is obtained from parsing trade-site listings."; "I'm sure these are not perfect and there might be errors or inconsistencies."; "anytime there is a new patch applied to the game its possible that weightings have been changed."
- **Conclusion: reuse of Craft of Exile weights in `data/` is not authorized by any public text**, so they are not distributed. pyoe2-craftpath shows the author grants permission on request. Direction: Phase 4 starts without CoE (deterministic guide steps where possible, plus clearly labelled estimated ranges with uniform weights within each mod group); Craft of Exile is not used at all ([ADR 0004](../adr/0004-minimal-external-dependencies.md)).

## 5. Crafting mechanics (current patch, for Phase 4)

Timeline (official forum):

- 0.4.0 "The Last of the Druids" (Dec 2025) — https://www.pathofexile.com/forum/view-thread/3883495: "Abyss has been added to the core game."; "Omen of Homogenising Exaltation and the Omen of Homogenising Coronation have been disabled from dropping."; "Added 4 new Augment items with new modifiers that you can craft onto your items."
- 0.5.0 "Return of the Ancients" / Runes of Aldur (May 2026) — https://www.pathofexile.com/forum/view-thread/3932540:
  - "All crafted modifiers are now guaranteed, but items can only have 1 crafted modifier at a time."
  - "Desecrated modifiers no longer count as crafted modifiers, but items are limited to 1 Desecrated modifier."
  - "Omen of Corruption can no longer be obtained." Omen of Recombination removed (existing copies deleted on login, paraphrase).
  - "Sanctifying an item now multiplies each modifier value based on the current value, instead of randomising values."
  - Greater/Perfect currencies rarer; Greater Transmutation/Augmentation minimum modifier level 55 → 44; Divine Orbs more common (paraphrase).
  - 13 Alloy currencies that replace an existing modifier, similar to Perfect Essences (paraphrase); Verisium Runeforging.
  - Correction (2026-11-30): "The Recombinator has been disabled. The Omen of Recombination has been removed." The "...including those of the Recombinator and Expedition Vendors." line only reclaims items from deprecated inventories. See [crafting-data.md](crafting-data.md#28-recombinator).
  - Many modifier eligibility/tier changes (e.g. "The "of the Parasite" and "of the Thirsty" Suffix Modifiers modifier can no longer roll.").
- 0.5.5 "The Forbidden Rites" (current league, Sept 2026) — https://www.pathofexile.com/forum/view-thread/4000864: no changes to exalt/regal/chaos, omens, desecration, recombinators or mod weights; Essence Atlas option "Doryani's Refined Formula" replaced by "Archaic Corruption".
- **1.0 Full Release, "Conquerors of Wraeclast", Dec 11, 2026** — https://www.pathofexile.com/forum/view-thread/4013917 (Nov 11, 2026): Reforging, "A new crafting system that allows players to replace unwanted item modifiers with permanently fractured modifiers", "including powerful new effects obtained through blood-infused materials".

Core currencies modelled by pyoe2-craftpath against 0.4.0 (transmute/augment/regal/chaos/exalt with Greater/Perfect tiers, annulment, fracturing, essences incl. Perfect, desecration, Dex/Sin omens) remain in the game per the notes above; full 1.0 notes are not out yet.

**Implication:** Phase 4 should not start before the 1.0 patch notes (Dec 2026); crafting rules in `data/` must be versioned per patch (`0.5.5`, `1.0`), and desecration weights remain unknown.

## Unconfirmed / follow-ups

- poe.ninja terms and limits: read https://poe.ninja/docs/api in a browser.
- poe2scout rate limits: none published; ask on their Discord if usage grows.
- Full 1.0 patch notes (crafting changes) after Dec 11, 2026.
- Path of Building PoE 2 export format: not covered here.
