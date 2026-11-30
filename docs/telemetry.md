# Telemetry (opt-in crafting data)

Issue #68. Denilson's rule (CLAUDE.md, [`architecture.md`](architecture.md) section 9): telemetry is opt-in, **always off by default**, turned on only by accepting a terms screen, and every new data type is a new terms version and a new acceptance. All telemetry is server-side: the app sends parsed records to our backend, which validates and aggregates them, and the app downloads the aggregates. Without telemetry the app uses only local data.

## For players (the terms, version 1)

The same text is the terms screen in the app (`src/lib/TelemetryTerms.svelte`) and the privacy page of the site.

- **What is collected.** For each normal, magic or rare item you price-check: item class, base type (not for magic items), item level, rarity, and for each explicit modifier its stat text with the numbers removed (e.g. `+# to maximum Life`), prefix or suffix and tier when the game shows them, and whether it is fractured. When you check the same item before and after using a currency on it: the modifiers added and removed and the currency exiled deduces from the change. A random installation id made when you accept, the app version and the league.
- **Never collected.** Item names, modifier values, your account, character, chat, clipboard text and anything from the game log (`Client.txt`). Your IP address is not stored. Sharing adds no clipboard read, key press or trade search: it only uses the price checks you already do.
- **Why.** To estimate how often each modifier rolls (crafting odds) from many players. The game does not show these weights. While sharing is on, exiled downloads the combined odds for your league.
- **Where it is kept.** On our server on Amazon Web Services (United States), run by the exiled developer. What your installation sends is kept for up to 180 days, then deleted. Only combined numbers per league are published (each modifier counted across at least 3 installations), as a public file.
- **Turning it off and deleting.** Uncheck the box at any time: sending stops at once and anything not sent yet is discarded. Turning it back on shows the terms again. **Delete my shared data** in the settings deletes everything stored for your installation and forgets its id.
- **Without sharing.** exiled uses only data on your computer: uniform odds, adjusted by what it learns from your own checks, which never leaves your computer.

## How it works

| Piece | Where | What |
|---|---|---|
| Consent | `crates/domain/src/telemetry.rs` | `TelemetryConsent` in `settings.json` (`telemetry`), `TERMS_VERSION`, `CURRENT_DATA_TYPES`; state `off` / `needs_consent` / `on` |
| Records | `crates/telemetry/src/record.rs` | `observe(item)`: parsed fields only; anything that does not look like game text (digits in a template, odd characters, too long) drops the record |
| Crafts | `crates/telemetry/src/craft.rs` | Two checks in a row of the same item (class, item level, base; rares also keep their name) whose diff fits one currency (`RuleInference`); ambiguous ones carry weights (regal 0.7 / essence 0.3, chaos 0.85 / perfect essence 0.15); a kept mod with other values, a removed fractured mod or two mods at once on a rare are dropped. With real league data loaded (published or cached, not the bundled synthetic league), the shell's `EngineInference` (`Engine::from_parsed` on both items + `Engine::infer`, methods grouped into the record's currencies) replaces the rules behind the `Inference` trait; items the data can't map fall back to the rules |
| Local learning | `crates/telemetry/src/local.rs` | Counts per league in `telemetry-local.json` (app data dir), always, never sent: mods seen on checked items and mods added by crafts |
| Queue and upload | `crates/telemetry/src/queue.rs`, `client.rs`, `src-tauri/src/telemetry.rs` | Queue in `telemetry-queue.json` (only while on, at most 2,000 records); a thread wakes every 30 s and sends batches of up to 200 records of one league when 100 wait or the oldest waited 30 minutes; failures put the batch back and wait 1 min doubling to 1 h (or `Retry-After`); a refused batch (4xx) is dropped |
| Aggregates | `crates/telemetry/src/weights.rs`, `client.rs` | `GET https://exiled.denilsonlehner.com/telemetry/<league-slug>/weights.json` every 12 h while on, with `If-None-Match` (an unchanged file is a `304`), in the crafting engine's `weights.json` shape |
| Weights for crafting | `get_crafting_weights` | Server aggregates only with telemetry on; else local weights (`WeightsOrigin::Local`); else uniform. The shell re-weights the shared `EnginePlanner` with them (`crafting::TemplateWeights`, keyed by stat template: a factor over the data weight) whenever they change; plans show the origin |
| UI | `src/lib/TelemetryToggle.svelte`, `TelemetryTerms.svelte` | Toggle in the overlay (above the footer) and in the settings (status, last upload, where the odds come from, deletion) |

Commands: `get_telemetry`, `accept_telemetry_terms(version)` (refused when `version` is not the app's `TERMS_VERSION`), `turn_off_telemetry`, `request_telemetry_deletion`, `get_crafting_weights`; event `telemetry-status`. `set_settings` never changes the consent.

### Weights

Crafts are not biased by what the player chose to check; checked items lean towards the good ones. So a mod's weight is `crafts_added + 0.2 × times_seen_on_checked_items` (`CHECK_WEIGHT`), the same formula locally and on the backend, and `samples` is the number of observations behind it.

### Backend API

Repository `delehner/exiled-site` (`api/`, `iac/`): Lambda behind an API Gateway HTTP API with throttling, a per-installation rate limit in DynamoDB, raw batches in a private S3 bucket (180 days), a daily aggregation into `telemetry/<league-slug>/weights.json` on the site bucket.

- `POST https://exiled-api.denilsonlehner.com/v1/batches`: a `Batch` (`schema` 1, `terms_version`, `data_types`, `install_id` 32 hex digits, `app_version`, `league`, `records`). `202` stored, `400` invalid, `429` rate limited (`Retry-After`).
- `POST https://exiled-api.denilsonlehner.com/v1/deletions`: `{"install_id": "..."}`. `202`: everything stored for the id is deleted; the next aggregation no longer counts it.

Changing what a record holds is a new `TERMS_VERSION` (and a new terms text here, in the app and on the site) and a new `SCHEMA_VERSION` the backend learns first.
