# 0008. Features share one domain layer and expose agent tools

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
6. **Nothing from the game log goes to an LLM provider.** Tool outputs never include `CharacterProgress`; the player tells the agent their level.
7. **The UI has one router** (`src/lib/nav.svelte.ts`); views link through routes that carry the context (slot, last checked item), never by importing each other. Navigating never starts a server action.

Details, data flows, events and the file ownership for parallel work: [`docs/architecture.md`](../architecture.md).

## Consequences

- Upgrades, crafting and the agent can be built and tested offline without `pricing`'s network stack or `build`'s XML parser.
- Up to four feature agents can work in parallel: each owns new crates, modules and panels; the shared edits are a few lines in `lib.rs`, `App.svelte` and the workspace manifest.
- A change to a `domain` type affects several features; it is made in the PR that needs it, with the TypeScript mirror (`src/lib/domain.ts`) in the same PR.
- `pricing` and `build` gain a dependency on `domain` (our own crate; no new external crate).
- The agent cannot use log data until Denilson decides otherwise; that would revisit this ADR and the CLAUDE.md rule.
