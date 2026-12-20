# Architecture: how the features talk to each other

Scope of the PoE 2 1.0 launch (Denilson, 2026-11-30): price check, build guide, build pricing, equipment and build upgrade suggestions, the agent (Phase 5) and the crafting guide, and **every feature must talk to the others**. This document says how. The decision is [ADR 0009](adr/0009-shared-domain-layer-and-agent-tools.md); the plan and phases are in [`plan.md`](plan.md); the GGG policy rules in [`CLAUDE.md`](../CLAUDE.md) override anything here.

## 1. Layers

```
                         src/ (Svelte UI)
        views: price · build · guide · upgrades (· filter) · craft · agent · settings
        one router: src/lib/nav.svelte.ts   shared TS types: src/lib/domain.ts
                               │ invoke / events
                               ▼
                 src-tauri/ (shell: the only place that composes)
     one State · one module per feature (builds.rs, guide.rs, upgrades.rs,
     crafting.rs, agent.rs) · ToolBackend impl · settings · hotkeys · capture
                               │
     ┌───────────┬───────────┬─┴─────────┬────────────┬────────────┐
  pricing      build       guide      upgrades     crafting      agent      (feature crates)
     └───────────┴───────────┴─────┬─────┴────────────┴────────────┘
                                domain   (shared vocabulary, pure)
                                   │
                              item_parser (the item model, the foundation)

  log_watcher, hotkey, file_log, sysmon: standalone, used by the shell only.
```

Dependency rules:

1. **`domain` is pure and small.** It depends only on `item_parser`, `serde` and `thiserror`: no I/O, no network, no async runtime, no Tauri. It holds types, small pure helpers and the traits a feature implements.
2. **Feature crates depend on `domain` (and `item_parser`), not on each other.** Allowed exceptions, each one way: `guide` → `build` (it reads the PoB tree, gems and item sets directly). `upgrades`, `crafting` and `agent` never depend on `pricing` or `build`: they receive prices, rates, profiles and plans as `domain` values.
3. **Each feature crate converts its own types into `domain` types** in one adapter file (`pricing/src/to_domain.rs`, `build/src/profile.rs`, later `crafting/src/domain.rs`). `domain` never knows a feature crate.
4. **Only the shell composes.** "Price this item, then compare it to my slot, then plan the craft" is orchestration, and it lives in `src-tauri/src/<feature>.rs`. That keeps every crate testable offline and lets features be built in parallel.
5. **The UI never links views directly.** Views call `navigate(route)`; the route carries the context (which slot, which item).

## 2. Shared types

All in `crates/domain` (mirrored for the UI in `src/lib/domain.ts`; a change to one changes the other in the same PR).

| Concept | Type | Produced by | Read by |
|---|---|---|---|
| Item | `item_parser::Item` (reused, not wrapped) | price check (clipboard), PoB import | everything |
| Character progress | `CharacterProgress` (class/ascendancy, level, area, area level; no character name) | shell, from `log_watcher::Progress` | guide; the agent only with the log sharing opt-in (`ProgressPermit`) |
| Build | `BuildProfile` | `build::Build::profile()` | build cost, upgrades, crafting, agent |
| Per-slot target | `SlotTarget`, `StatTarget` (template + minimum + weight; `hybrid` groups the lines of one hybrid mod) and `ItemEffect` (rune effects: affix caps, mod families that roll) | `SlotTarget::from_item` | upgrades, crafting, guide (gear steps) |
| Slots | `slot::SLOT_ORDER`, `slot_rank`, `slots_for_item_class`, `item_class_for_slot` | — | price check links, upgrades, build cost |
| Price | `Price` (display value + unit, **`base_value`** in the league's base currency, origin, range, listings, url) | `pricing::Quote::to_price` | upgrades, crafting, agent, UI |
| Rates | trait `Rates` (base unit, divine price, currency values) | `pricing::Snapshot` via `Pricer::rates_snapshot()` | crafting, upgrades, agent |
| Build cost | `BuildCostSummary`, `SlotCostSummary` (per tier, base unit, trusted prices only (`BuildCost::settle`: robust price, doubtful ones left out), each tier's own total with its own missing slots (`*_missing`; `*_own` the same), `compared_slots`/`not_compared` informative; `partial` when any is missing or the run stopped) | `pricing::BuildCost::summary()` | upgrades, agent |
| Craft target / plan | `CraftTarget` (from a `SlotTarget`: rolled lines only, `max_tier` preferred over the exact PoB roll), `CraftPlanSummary` (expected cost excluding what is listed in `unpriced`, std dev, p10/p50/p90, chance per attempt, exact or simulated, steps, data version, `WeightsOrigin`; mirrors the engine's `Evaluation`, #70), trait `CraftPlanner` (`plan(target, rates, base_price?)`; `plans(..., CraftRequest)` → `CraftPlans`: the ranked options with chance within budget, risk and notes, skipped strategies, unmatched stats), `CraftOptionSource` (best plan per build slot, for the upgrades optimizer) | crafting engine adapter (`crafting/src/domain.rs`) | upgrades, UI, agent |
| Upgrade | `SlotComparison`, `StatDelta`, `UpgradeSuggestion` (source: checked / buy / craft; cost; gain per divine), `UpgradeReport` (suggestions + `InvestmentPlan` per `RiskView`: expected / conservative p90; steps in invest order, fit chance, `Solver`) | `upgrades` | UI, agent |
| Guide | `GuideStep` (passives, ascendancy, gem, gear, note), `GuidePosition` | `guide` | UI, agent |
| Gear for your level | `GearProgression`, `GearStat` (now target + goal per slot) | `upgrades::progression` | guide view (priced on click via `pricing`) |
| Agent tools | `ToolName`, `ToolSpec`, `ToolCall`, `ToolOutput`, `ToolError`, `TurnBudget`, `TradePermit`, `ProgressPermit`, trait `ToolBackend` | `domain::tools` | `agent`, shell |
| Telemetry | `TelemetryConsent` (off by default, accepted terms version and data types, install id), `TelemetryState`, `TelemetryDataType`, `WeightsOrigin` (uniform / local / server) | settings (#68) | crafting (which weights), UI (toggle and terms), every collector |

Money rule: every number that is compared or summed across features is in the poe2scout base currency of the league (`Rates::base_unit`, e.g. Exalted Orb). Display units (divines above one divine) are for the UI only. Every price carries its origin (`poe2scout`, `trade`, `craft_estimate`), shown next to it in the UI and cited by the agent.

## 3. Data flows

Server actions are marked **[trade]** (one search + one fetch through the trade rate limiter) and **[scout]** (the poe2scout snapshot, refreshed at most once per `Config::refresh`). Everything else is local.

### 3.1 Price check → "is this an upgrade?" → "craft vs buy"

1. Hotkey → one Ctrl+C (ADR 0007) → one clipboard read → `item_parser::parse` → price: **[scout]** for currency/uniques/gems, **[trade]** for normal/magic/rare when trade is on (ADR 0002). The shell keeps the parsed item as `last_check` (never the clipboard text).
2. With a build imported, the result offers **Compare to my slot** when `slots_for_item_class(item.item_class)` is not empty (rings: choose Ring 1 or Ring 2). → `navigate({view: "upgrades", compare: {kind: "last_checked"}, slot})` → `upgrades::compare(profile.slot(slot), item)` → `SlotComparison`, ranked with the price from step 1. No new request.
3. For a non-unique, **Craft guide** → `navigate({view: "craft", target: {kind: "last_checked"}})` → `CraftTarget` from the item → `CraftPlanner::plan(target, rates, base_price)` with **[scout]** rates → buy (the step 1 price) vs craft (mean, p50, p90). A new buy search only on the player's click ("Search buy price": **[trade]**, ADR 0005).

### 3.2 Build import → guide + cost + targets → craft plan → upgrades

1. Paste a PoB code → `build::decode` → `Build` (kept in the shell) → `Build::profile()` → `BuildProfile` with one `SlotTarget` per equipped item.
2. **Guide:** `guide` turns the `Build` (tree specs as levelling stages, skill sets, item sets) into `GuideStep`s; gear steps carry their `SlotTarget`, and the last item set is the long-term goal. The shell adds the gear for the player's level: `upgrades::progression::plan(profile, …, level, pricing::progression_fraction(level, build level), last BuildCostSummary)`; "Price it" runs `Pricer::price_progression` (one trade search per click).
3. **Cost:** "Price this build" (click only, ADR 0006) → N × **[trade]** in sequence + **[scout]** → `BuildCost` → `summary()` → `BuildCostSummary` kept in the shell.
4. **Craft plan for a slot:** Character → Gear (or Summary, Upgrades) → slot → **Craft** → `CraftTarget::from_slot` (none for uniques) → `CraftPlanner::plan(target, rates, None)` with **[scout]** rates.
5. **Upgrades:** `upgrades::report(profile, build cost summary, last check, craft plans, rates, budget)` → `UpgradeSuggestion`s ranked by `gain_per_divine` (score per divine spent) and the build-wide `InvestmentPlan` (one option per slot within the budget, knapsack with resistance/attribute caps; `crates/upgrades/src/optimize.rs`). Only cached data: without a build cost the view asks for the "Price this build" click.

### 3.3 Log progress → guide position

`log_watcher` (only with the setting on, read-only) → `Progress` → shell converts to `CharacterProgress` → `guide::position(steps, level, area)` → `GuidePosition` → `guide-position` event → the guide view shows only the next steps. With the log off, the player types the level (or the build's level is used). Nothing from the log leaves the machine, except through the agent's opt-in (section 4, rule 6).

### 3.4 Agent

Player sends a message → shell creates `TurnBudget::for_user_message(TurnLimits::from_settings(trade_enabled, assistant_trade).with_progress_sharing(log_enabled, share_progress))` → `agent` loop: provider → tool calls parsed into `ToolCall` → `budget.admit(&call)` → `ToolBackend::call(&call, admission)` (shell) → `ToolOutput` JSON back to the model → streamed answer (`agent-message` events). See section 4.

### 3.5 Loot filter

`crates/filter` (pure) + `src-tauri/src/filter.rs`. The shell reads the player's filter (only from the folder confirmed in `settings.loot_filter`, through `filter::store`) or NeverSink's cached file (pinned commit and SHA-256, `filter::neversink`), asks `Pricer::price_lists` for poe2scout prices and the active build for its `BuildProfile`, and calls `filter::generate` (blocks) and `filter::compose` (header + blocks + a copy of the original, read back before it is offered). `filter_save` hands the text to the shared guarded writer `fs_save.rs` (native Save dialog, new file only; the same writer as the guide's **Save .build** and the Build view's **Export .build**). The feature never sends input to the game and never selects or reloads a filter; the agent has no filter tool (`ToolName` has none). Not in 1.0: GGG's Item Filters API (OAuth, `account:item_filter`), planned for a later release.

## 4. Agent tools

Every feature is one typed, read-only tool (`domain::tools`; names, descriptions and JSON schemas in `ToolName::spec`):

| Tool | Input | Output | Network | Served by |
|---|---|---|---|---|
| `price_item` | `item`: `last_checked` / `slot` / `text` (pasted by the player) | `PricedItem` (with `Price`) | **Trade** (permit) or scout | `pricing` |
| `build_summary` | — | `BuildProfile` + `progress` (only with a `ProgressPermit`) | Local | `build` |
| `build_cost` | — | last `BuildCostSummary` or `null` | Local (never starts a run) | `pricing` (cached) |
| `slot_targets` | `slot?` | `SlotTarget[]` | Local | `build` |
| `craft_plan` | `slot` | `CraftPlanSummary` | Scout | `crafting` |
| `suggest_upgrades` | `slot?`, `budget_divines?`, `limit?` | `UpgradeReport` (same as the upgrades view) | Scout | `upgrades` |
| `guide_next_steps` | `level?`, `count?` | `GuideStep[]` + `progress` (only with a `ProgressPermit`; otherwise the level comes from the player or the build) | Local | `guide` |
| `vendor_search_string` | `preset?` (`upgrades` / `crafting_bases`) | `VendorSearch` (same string as the Upgrades view's Vendor section; item levels only from a planner already loaded) | Local | `upgrades::vendor` |

Policy, enforced in code where possible:

1. **Only inside a player message.** The agent runs when the player sends a message, never from a timer, event, hotkey or log line. A `TurnBudget` lives for that one message.
2. **At most one trade search per message.** `TurnBudget::admit` hands a `TradePermit` (not `Clone`, not deserializable, only created there) to the first `price_item` call of the message, and only when both trade pricing (ADR 0002) and **Let the assistant search trade** (new setting, off by default) are on. The search still goes through the pricer's rate limiter, with no retry; a refusal comes back as `ToolError::RateLimited` and the model must tell the player. A `ToolBackend` must not search trade without the permit: the shell's agent pricing function takes the `TradePermit` by value, so the search spends it. The permit goes to the first `price_item` of the message; the system prompt tells the model so. Until #63 lands, `ItemRef::LastChecked` answers `ToolError::NoItem`.
3. **No build pricing run from a tool.** `build_cost` returns the last result; the UI offers the "Price this build" button (ADR 0006 stays click-only).
4. **At most `TurnLimits::MAX_TOOL_CALLS` (8) tool calls per message**; then `ToolError::TooManyCalls`.
5. **Read-only and no game input.** No tool sends input to the game, reads the clipboard or the screen, or writes files. `price_item` prices the last checked item, a build item or text the player pasted.
6. **Log data only with its own opt-in** (Denilson, 2026-11-30; CLAUDE.md). A separate setting, **Share level and zone with the AI provider** (off by default; its text says the data goes to the provider the player chose), lets the agent send only the level, class/ascendancy and current zone/area level (`CharacterProgress`, which has no character name). A third setting, **Share passive changes with the AI provider** (off by default, its own consent), gives a `PassivePermit` that lets the tools read the live passive tree and attach the names of the last passives allocated or refunded; without it only the PoB-imported tree is seen (`passive-tree-from-log`). `TurnBudget::admit` hands a `ProgressPermit` only to tools with `ToolSpec::uses_progress` (`build_summary`, `guide_next_steps`) and only when the game log and the sharing setting are both on; Tool outputs carry progress only as `SharedProgress` (private constructor, no `Deserialize`), which only `ProgressPermit::share` creates, so log data cannot reach the provider without the opt-in by construction. Nothing else from `Client.txt` is ever sent. Without the permit, guide steps come only from the level the player stated or the build's level, never from a cached `GuidePosition` computed from the log.
7. **Numbers from tools only.** The system prompt forbids the model to estimate prices or probabilities; the UI shows the tool and origin behind each number (plan, Phase 5).

Providers and keys: `crates/agent` defines `LlmProvider` (normalized tool calling, streaming). Anthropic first; model ids in configuration, never in code (current Claude 5 family defaults: `claude-haiku-5-5` for fast, `claude-sonnet-5-5` for reasoning, `claude-opus-5-5` optional). Other providers (OpenAI, Google, Ollama) later behind the same trait. Keys are BYOK, stored in the OS keyring (Windows Credential Manager), never in `settings.json` or logs, and sent only to the provider's endpoint. No OAuth login to consumer subscriptions.

## 5. Shell state and events

One `State` in `src-tauri/src/lib.rs` (`app.manage(Arc<State>)`) holds everything the features share. Each feature owns one sub-state struct in its own module and adds one field:

| Field | Owner module | Holds |
|---|---|---|
| `pricer` | `lib.rs` | `pricing::Pricer` (poe2scout cache, trade source, rate limiter, build cost cache) |
| `settings` | `settings.rs` | `Settings`, including `TelemetryConsent` (#68) and the agent's opt-ins (#66) |
| `last_check` | `lib.rs` (issue #63) | `LastCheck`: last parsed `Item` from the hotkey and, once priced, its `Quote` (a check id keeps a late quote off a newer item); in memory only. The single source of the checked item for the price links, upgrades, crafting's buy price and the agent's `ItemRef::LastChecked` |
| `check_seq` | `lib.rs` | id of the latest price check |
| `builds` | `builds.rs` | `Build`, `BuildCost`, run state |
| `game_log` | `game_log.rs` | watcher and `LogStatus` |
| `guide` | `guide.rs` (#64) | steps for the current build, manual level |
| `upgrades` | `upgrades.rs` (#65) | the craft option source (`PlannerOptions` over crafting's planner once the data loads; `NoCraftOptions` before) |
| `crafting` | `crafting.rs` (#67) | the shared `Arc<EnginePlanner>` (league data + the telemetry weights in use), last plans, "Search buy price" results |
| `telemetry` | `telemetry.rs` (#68) | collector (craft detector with `RuleInference`, or `EngineInference` once real league data is loaded), local counts, upload queue, server aggregates |
| `agent` | `agent.rs` (#66) | conversation, provider, cancel flag |

Events (Rust → UI):

| Event | Payload | When |
|---|---|---|
| `check` | `CheckEvent` | price check press (`parsed` first; `priced`/`no_price` only with the price automatic or after the **Price** button) |
| `wealth-updated` | `StackApplied` | the press, with "Update Wealth when I check a currency" on |
| `build-price`, `build-price-done` | `BuildProgress` + `set`, `{set, cost}` | build or current-gear pricing (`set` is `build` or `gear`) |
| `log-status` | `LogStatus` | log watcher (exists) |
| `build-changed` | `BuildProfile` or `null` | import/clear; guide, upgrades and crafting reset their caches |
| `guide-position` | `GuidePosition` | level or zone changed, manual level set |
| `craft-plan` | `CraftPlanSummary` or error | a plan finished (runs off the UI thread) |
| `agent-message`, `agent-tool` | text delta / tool name + origin | agent streaming |

Rules: commands return data; events only notify. A view opened in the middle of something asks for the current state with a `get_*` command (as `get_build_price_state` does). Invalidation flows from `build-changed` and `check`; no feature polls another.

## 6. UI navigation

`src/lib/nav.svelte.ts` (types in `src/lib/routes.ts`): `nav.route` is one of the five tabs, `character` (`tab?`: `summary`, `build`, `gear` or `upgrades`; `slot?`, `compare?`), `price`, `guide` (`stepId?`), `wealth` and `settings` (`section?`), or a sub-screen: `craft` (`target`), `agent` (`prompt?`, pre-filled, never auto-sent) and `filter` (opened from Upgrades' **Loot filter** button), with a short back stack. The old `build` and `upgrades` routes in the table below are still accepted and mapped into the Character tab (`LegacyRoute`). A new price check always shows `price` (the item overview, never `craft`) and clears the stack.

| From | Link | To |
|---|---|---|
| Price check result (item with a slot, build imported) | Compare to my slot | `upgrades` with `compare: last_checked` |
| Price check result (normal/magic/rare) | Craft guide | `craft` with `target: last_checked` |
| Price check result | Ask the assistant | `agent` with a pre-filled prompt |
| Character → Gear, a slot | Upgrades / Craft (not uniques) | `upgrades` with `slot` / `craft` with `target: slot` |
| Build cost, a slot | Craft vs buy | `craft` with `target: slot` |
| Guide, gear step | Find an upgrade / Craft it | `upgrades` / `craft` with the step's slot |
| Upgrades, a craft suggestion | Open plan | `craft` with `target: slot` |
| Craft view | Upgrades for this slot | `upgrades` with `slot` |

Navigating never sends a request to the trade API or reads the clipboard: a view opened by a link shows cached results and waits for a click.

`App.svelte` is the shell (change `overlay-ia-personagem-hub`): the header (logo or "Back" on a sub-screen, the "AI" button that opens the assistant, hide), the character strip (`src/lib/shell/CharacterStrip.svelte`, the active profile with switch/choose), five tabs (Character with the sub-tabs Summary, Build, Gear and Upgrades; Price; Guide; Wealth; Settings) and the one undo toast (`src/lib/ui/UndoToast.svelte`, `offerUndo` in `src/lib/undo.svelte.ts`). The routes and their pure helpers are in `src/lib/routes.ts`: craft, the assistant and the loot filter are sub-screens that keep the tab they came from lit, and the old `build`/`upgrades` routes map into the Character tab. Each tab is one component in `src/lib/tabs/` that renders its feature's panels (`BuildPanel`, `UpgradesPanel`, `GuidePanel`, `WealthPanel`, `SettingsPanel`, the price view's `ItemHub`) with the route's context. The price tab reads the build (`get_build`) and the item's slots (`item_slots`, a wrapper over `domain::slot::slots_for_item_class`) to decide which links to show: "Compare to my slot" offers the item's slots the build has (all of them when it has none), one button per slot when there are several. A view opened with `last_checked` reads the item with `get_last_check`, and the Rust side of upgrades, crafting and the agent read the same `last_check` (memory only; `None` before the first check, after a check that found no item, and after a restart).

### How the features feed each other (1.0 integration)

- **Crafting → upgrades.** When crafting's league data loads (and each time its weights change), `crafting.rs` hands `upgrades::PlannerOptions` over the shared planner to the upgrades (`SlotPlanner`: best plan per slot with a 1.5 s search; the deadline also bounds each candidate's exact evaluation, so a slot never runs far past it), so the build-wide plan weighs crafting each non-unique slot. The upgrades report loads the data the first time. The UI never waits on it unbounded: Character → Summary shows once the memory reads arrive (15 s limit) and fills the next-upgrade card on its own (90 s limit), and Upgrades waits at most 15 s for its context and 90 s for the report, each with **Try again** (`src/lib/bounded.ts`, `settleWithin`).
- **Telemetry ↔ crafting.** The planner uses `get_crafting_weights`' weights (server aggregates only with telemetry on, else this machine's own counts) through `crafting::TemplateWeights` (keyed by stat template, a factor over the data weight), re-weighted when they change; without weights, the data's own. With real league data (published or cached, not the bundled synthetic league), telemetry's craft detector explains crafts with `EngineInference` (`Engine::from_parsed` + `Engine::infer`, grouped into the record's currencies), falling back to the rules for items the data can't map. Consent rules are unchanged: nothing is sent without telemetry on.
- **Agent → everything.** `suggest_upgrades` is the upgrades `report` (truncated to `limit`), `craft_plan` is crafting's `craft_plan_for_agent`, `guide_next_steps` is `guide::agent::next_steps` (progress only through the message's `ProgressPermit`), `price_item` of `last_checked` reuses the check's quote (no new search), `build_cost` returns the last build price.

## 7. Policy matrix

| Action | Game input | Clipboard | Trade | poe2scout | Leaves the machine |
|---|---|---|---|---|---|
| Price-check hotkey | one Ctrl+C (ADR 0007) | one read | 1 search + 1 fetch if trade on | snapshot | item to GGG trade (as search filters) |
| Vendor search hotkey (opt-in, off by default, ADR 0010) | Ctrl+F, Ctrl+A, Ctrl+V once each | one read (to restore it) + our text written, then the old text | — | — | nothing |
| Search again / Search buy price (click) | — | — | 1 + 1 | — | filters |
| Price this build (click) | — | — | N, sequential, rate-limited (ADR 0006) | snapshot | filters |
| Navigate, compare, upgrades, guide | — | — | — | — | nothing |
| Craft plan | — | — | — | snapshot | nothing (the league data bundle is downloaded from our site, `updates/crafting-data/`, with no player data) |
| Loot filter: list/read folder (after the player confirmed it) | — | — | — | — | nothing (read-only, bounded) |
| Loot filter: download NeverSink's (click) | — | — | — | — | one HTTPS GET to `raw.githubusercontent.com` (pinned commit and SHA-256), nothing about the player |
| Loot filter: Save filter (click, Save dialog) | — | — | — | snapshot | nothing; one new `.filter` file where the player confirms; the game is never told (the player selects and reloads it) |
| Copy PoB code (Build view, click) | — | our text written (the imported build's code), never during a hotkey press | — | — | nothing |
| Export .build (Build view, click, Save dialog) | — | — | — | — | nothing; one `.build` file where the player confirms (the game's Build Planner folder by default). At startup, one HTTPS GET of the pinned export ids from our site (`updates/data/build-export/`, SHA-256 checked), nothing about the player |
| Open FilterBlade (click) | — | — | — | — | the browser opens a fixed URL; exiled sends nothing |
| Log watcher (setting on) | — | — | — | — | nothing |
| Agent message | — | — | ≤ 1 + 1 with permit | snapshot | the message, tool outputs (build, items, prices) to the player's LLM provider; level, class/ascendancy and zone only with the log sharing opt-in |
| Telemetry (opt-in, accepted terms) | — | — | — | — | parsed fields and enum/number events of the accepted data types (crafting, app usage, gameplay from `Client.txt`) to our backend; never account, character names, chat, item text, clipboard text or player names |
| Aggregates download | — | — | — | — | nothing (download only) |
| Game icons (views that show one) | — | — | — | — | one plain HTTPS GET per icon to `web.poecdn.com` (GGG's CDN, the address the trade site or poe2scout returned): the icon's address and the app's version in the request, nothing about the player. With trade on: one GET of the trade site's static item list (`/api/trade2/data/static`, no search) per session, for icon addresses |

## 8. Parallel work

The feature issues are split so up to four agents can work at once with little file overlap. Each owns new files; the shared touch points are a few lines, resolved at rebase when it is that PR's turn to merge.

| Issue | Owns (new files unless noted) | Touches (only these lines) |
|---|---|---|
| #63 Navigation + last check | `src/App.svelte`, `src/lib/nav.svelte.ts`; link buttons in `QuoteView.svelte`, `BuildPanel.svelte`, `BuildCostPanel.svelte` | `lib.rs`: `last_check`, `get_last_check` |
| #64 Build guide | `crates/guide/**`, `docs/research/passive-tree-data.md`, `data/passive-tree/**`, `src-tauri/src/guide.rs`, `src/lib/GuidePanel.svelte` | shared touch points |
| #65 Upgrades | `crates/upgrades/**`, `src-tauri/src/upgrades.rs`, `src/lib/UpgradesPanel.svelte`, `src/lib/SlotCompare.svelte` | shared touch points |
| #66 Agent | `crates/agent/**`, `src-tauri/src/agent.rs`, `src/lib/AgentPanel.svelte`; `settings.rs`, `SettingsPanel.svelte` and `types.ts` (`Settings`) this round | shared touch points, `docs/dependencies.md` (`keyring`) |
| #68 Telemetry (after #66) | crafting `WeightSource` (server aggregates), telemetry client in the shell, terms screen, backend in `exiled-site` | `settings.rs` and `SettingsPanel.svelte` **after #66 merges** (sequential, same files); `domain::telemetry`; crafting `WeightSource` as a contact point with #57/#67 |
| #67 Crafting UI + integration | `crates/crafting/src/domain.rs`, `src-tauri/src/crafting.rs`, `src/lib/CraftPanel.svelte` | shared touch points; the rest of `crates/crafting` is #57's |

Shared touch points: `Cargo.toml` (`members`), `src-tauri/Cargo.toml` (one dependency line), `src-tauri/src/lib.rs` (`mod`, one `State` field, the `generate_handler!` entries), `src/App.svelte` (one view branch), `CLAUDE.md`/`README.md` (one Layout line), `docs/install.md` (one section per feature). Changing a `domain` type is allowed in the PR that needs it, with `src/lib/domain.ts` updated in the same PR and called out in the description.

Suggested order: #63, #64, #65 and #66 start together (all depend only on `domain`); #67 starts when #57 (engine) and #56 (data) are on `main`. #68 (telemetry) follows #66 for `settings.rs`/`SettingsPanel.svelte`, and meets #57/#67 at the crafting `WeightSource`. The 1.0 integration PR merged them all and wired the agent's guide, upgrades and craft tools, the shared `last_check`, crafting as the upgrades' craft source, and telemetry's weights and inference into the crafting planner (section 6).

## 8.1 Game icons

Icons are never shipped or committed: the app fetches them at run time from the addresses GGG's own APIs return (the trade `item.icon`, poe2scout's `IconUrl`), on `web.poecdn.com` only. `crates/icons` (`IconCache`, used by `src-tauri/src/game_icons.rs`, command `get_icon`) accepts only `https://` URLs on that host, no credentials and no port, downloads at most 256 KB per image, checks the bytes are a PNG, JPEG, WebP or GIF (never SVG), stores them under the app cache dir (`icons/<sha256 of the URL>`) and keeps the cache under 32 MB, oldest files first. Redirects are not followed. A cache hit marks the file as used (LRU eviction), a leftover `.part` file is removed after 10 minutes, and a failed write never hides the icon. With trade on, the trade site's static item list (`/api/trade2/data/static`, read once per session) fills the icons poe2scout lacks (runes, essences, omens, fragments). A failed icon is asked again after 60 s. The frontend (`src/lib/gameIcon.ts`, `GameIcon.svelte`, `Money.svelte`) asks only for the icons of the views on screen, three at a time, and shows the SVG glyph or the unit abbreviation when an icon is missing or offline. The icon's `data:` URL is what the page gets, so the CSP needs no remote `img-src`.

## 9. Telemetry

Denilson's rule (2026-11-30), also in CLAUDE.md; implementation in #68:

- **Opt-in, always off by default.** Turning it on requires accepting a terms screen: what is collected, why, where it is kept, for how long, how to turn it off and how to request deletion by the pseudonymous installation ID. A toggle in the overlay opens the terms; nothing is sent without acceptance. The terms have one toggle per data type (crafting, app usage, gameplay from `Client.txt`), all off by default, and an event is queued only with its own type's toggle (change `usage-telemetry`).
- **Versioned consent.** `TelemetryConsent` stores the accepted terms version (`telemetry::TERMS_VERSION`) and data types. A new data type or terms change bumps the version; the state becomes `NeedsConsent` and nothing is sent until the player accepts again. Turning it off stops sending at once and clears the acceptance, so turning it back on always shows the terms screen again; the random installation id stays so the player can still request deletion, and deletion forgets it.
- **Server-side only.** Data goes to our backend, which validates and aggregates; the app downloads aggregates (first: crafting weights per league). No feature reads another player's raw data.
- **Local without telemetry.** Without consent the player uses only local data: `WeightsOrigin::Uniform` or `WeightsOrigin::Local` (learned from their own checks and crafts). Every craft estimate shows its `WeightsOrigin`.
- **Never sent, under any consent:** account, character names, chat, item text, clipboard text, player names. Gameplay (level, zones, time per act, deaths, passive nodes) may be sent only under the gameplay consent, as numbers and enums, with the character as a random per-character UUID kept locally. Records and events are built from parsed fields and an enum allowlist (`domain::telemetry::events`), never raw text.
- Collection piggybacks on what the player already does (the price-check hotkey); telemetry never adds a clipboard read, a game input or a trade request.
- Implementation: `crates/telemetry` (records, craft detection, local counts, queue, client), `src-tauri/src/telemetry.rs` (consent commands, background sending, `get_crafting_weights` for the craft view), the backend in `exiled-site` (`api/`, `iac/`). Details and the terms text: [`telemetry.md`](telemetry.md).

## 10. Open questions

- ~~**Passive tree data source** (#64)~~: decided: GGG's official `poe2-skilltree-export`, reduced by a generator, published on our CDN and verified by hash ([`research/passive-tree-data.md`](research/passive-tree-data.md)). PoB's data is not copied.
- **Stat weights** for upgrades: v1 in `crates/upgrades/src/stats.rs` (1.0; life 1.5; 125% cap; resistances and attributes up to the build's total); a data file if they grow.
- ~~**Equipped gear**~~: decided: the player captures their own gear, one F2 press per equipped slot (`gear.rs`, change `guided-character-capture`), saved per character profile; in the upgrades, slots without captured gear count as empty. GGG's OAuth API is still closed (`CharacterSource` is ready for it).
