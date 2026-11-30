# 0009. Features share one domain layer and expose agent tools

- Status: accepted
- Date: 2026-11-30

## Context

The scope Denilson set for the PoE 2 1.0 launch (2026-12-11) is price check, build guide, build pricing, upgrade suggestions, the agent (Phase 5) and the crafting guide, and every feature must talk to the others: a priced item leads to "is this an upgrade for my build?" and "craft or buy?", the build feeds the guide, the cost, the slot targets and the craft plans, the log positions the guide, and the agent uses all of them. Today `pricing` and `build` each have their own types and only the Tauri shell links them (`pricing` uses `build` only in tests). Adding four features the same way would make every pair of features depend on each other, block parallel work on shared files, and leave the agent with no common way to call them. The plan (Phase 5) already asks for each module to expose typed, read-only tools.

## Decision

1. **One shared domain crate, `crates/domain`.** Pure Rust (depends only on `item_parser`, `serde`, `thiserror`): the cross-feature types (`BuildProfile`, `SlotTarget`, `StatTarget`, `Price`, `Rates`, `BuildCostSummary`, `CraftTarget`, `CraftPlanSummary`, `SlotComparison`, `UpgradeSuggestion`, `GuideStep`, `GuidePosition`, `CharacterProgress`) and the traits a feature implements (`Rates`, `CraftPlanner`, `ToolBackend`). `item_parser::Item` is reused, not wrapped. The name `domain` avoids clashing with Rust's built-in `core` crate.
2. **Feature crates depend on `domain`, not on each other** (one exception: `guide` reads `build`). Each converts its own types into `domain` types in one adapter file (`pricing/src/to_domain.rs`, `build/src/profile.rs`, `crafting/src/domain.rs`). Only the Tauri shell composes features.
3. **One unit for money.** Every cost compared or summed across features is in the league's poe2scout base currency (`Rates::base_unit`); every price carries its origin (poe2scout, trade, craft estimate).
4. **Agent tools are typed in `domain::tools`:** `price_item`, `build_summary`, `build_cost`, `slot_targets`, `craft_plan`, `suggest_upgrades`, `guide_next_steps`, each with a JSON schema and its network use (local, poe2scout, trade). The shell implements `ToolBackend`; the agent crate only sees the trait.
5. **Agent trade searches are user-initiated per message.** A `TurnBudget` is created for each player message; it allows at most 8 tool calls and at most one trade search, through a `TradePermit` only it can create, and only when trade pricing and "Let the assistant search trade" (off by default) are both on. The search still goes through the trade rate limiter without retries. No tool starts a build pricing run (ADR 0006 stays click-only). No tool sends game input or reads the clipboard.
6. **Game log data reaches the LLM provider only with its own opt-in** (Denilson, 2026-11-30). A separate setting, off by default, lets the agent send the level, class/ascendancy and current zone/area level, and nothing else from `Client.txt`, to the provider the player chose; only `build_summary` and `guide_next_steps` get it, through a `ProgressPermit` that only the `TurnBudget` creates. The CLAUDE.md rule now says so.
7. **The UI has one router** (`src/lib/nav.svelte.ts`); views link through routes that carry the context (slot, last checked item), never by importing each other. Navigating never starts a server action.
8. **Telemetry is part of the domain model, opt-in and off by default** (Denilson, 2026-11-30): `domain::telemetry` holds the consent (accepted terms version and data types; a new data type means new terms and new consent) and `WeightsOrigin`. All telemetry is server-side (backend aggregates, the app downloads aggregates); without it only local data is used; item names, account, character, clipboard text and `Client.txt` data are never sent. Implementation in #68.

Details, data flows, events and the file ownership for parallel work: [`docs/architecture.md`](../architecture.md).

## Consequences

- Upgrades, crafting and the agent can be built and tested offline without `pricing`'s network stack or `build`'s XML parser.
- Up to four feature agents can work in parallel: each owns new crates, modules and panels; the shared edits are a few lines in `lib.rs`, `App.svelte` and the workspace manifest.
- A change to a `domain` type affects several features; it is made in the PR that needs it, with the TypeScript mirror (`src/lib/domain.ts`) in the same PR.
- `pricing` and `build` gain a dependency on `domain` (our own crate; no new external crate).
- The agent sees level and zone only when the player opted in; with the setting off it asks the player.
- Every craft estimate carries where its weights came from, so local and server-aggregated probabilities are never confused.
