# exiled

Desktop overlay for Path of Exile 2 (Tauri 2 + Svelte 5, Rust). Plan and phases: [`docs/plan.md`](docs/plan.md). Decisions: [`docs/adr/`](docs/adr/).

## Non-negotiable (GGG third-party policy)

Read-only, always. Any change that breaks one of these is out of scope, no matter who asks:

- One server action per key press. The only input ever sent to the game is one Ctrl+C ([ADR 0007](docs/adr/0007-one-key-price-check.md)): only on a manual press of the price-check hotkey, only with "Copy the item for me" on and Path of Exile 2 as the foreground window, exactly one Ctrl+C (key down/up, after releasing the Shift/Alt the hotkey left held), followed by one clipboard read. Never another key, never repeated, never from a timer, file change, screen read or any other trigger; no cursor movement, no clicks.
- Clipboard/screen read only once per manual key press, with the user aware of it. Never log clipboard text that is not an item.
- No game memory reads, no client file changes, no information the game does not show.
- Game log (`Client.txt`): read only while the player has the setting on (off by default, with text saying what is read), opened read-only with shared access, never locked, written or truncated; reading it never triggers anything in the game, and only what the log already shows the player is surfaced. Nothing from it leaves the machine.
- No reverse-engineered endpoints except behind an isolated, optional, rate-limited interface (trade API, see plan).
- No credentials in code or binaries; user API keys go to the OS keyring.
- Keep the "not affiliated with Grinding Gear Games" notice in the README and the UI.

## Layout

- `crates/item_parser`: pure Rust, no Tauri. Item text → `Item`. Fixtures in `tests/fixtures/*.txt`; every parser change adds or updates a fixture. Prefer real in-game captures over hand-written ones.
- `crates/pricing`: price sources. poe2scout for currency and uniques; the trade API for normal/magic/rare items in `src/trade/`, behind the `RarePriceSource` trait, off by default, rate-limited from the response headers, one search + one fetch per key press or per "Search again" click (editable filters in `src/filters.rs`, never searched on input; ADR 0005), no credentials (ADR 0002). Build cost in `src/build_cost.rs`: every equipped slot in three tiers (budget, recommended, ideal; rules on `Tier`), uniques from poe2scout, trade searches only on the "Price this build" click, one at a time through the rate limiter, cancellable, no retries, cached 30 min (ADR 0006). Pure Rust, testable offline with JSON fixtures; `cargo test -p pricing -- --ignored` hits the live APIs.
- `crates/build`: pure Rust, no Tauri. Path of Building (PoE 2) build code → `Build` (base64 url-safe → zlib/gzip inflate, capped at 8 MiB → `<PathOfBuilding2>` XML via roxmltree, DTDs off). PoB's item text is converted to the game layout and parsed with `item_parser`; the raw text is always kept. Format notes and sources: `docs/research/pob-poe2-format.md`. Only the export format is read; never copy PoB code or data (MIT, but we do not embed it). Fixtures in `tests/fixtures/` (`real_*.code` are real exports with identifiers zeroed; synthetic ones say so in a header comment). No network: build site URLs (pobb.in, poe.ninja) are not fetched. `src/summary.rs`: what the overlay shows (`Build::summary`, `Build::equipped_items`: one entry per item, canonical slot order).
- `crates/hotkey`: pure Rust, no Tauri, only `serde`. Hotkey text (`Ctrl+Shift+Y`, or the browser's `Ctrl+KeyY`) → `Shortcut` in canonical form (what `tauri-plugin-global-shortcut` parses); refusals only for safety and function (no Ctrl/Alt except F-keys, Windows key, Enter/Esc/Backspace, any Ctrl+C, C for the price check, clipboard and Windows shortcuts, duplicates) and warnings for gameplay keys (WASD, arrows, Space, the left-hand cluster, Path of Exile 2 default bindings) and AltGr: the player may pick any of those; `Hotkeys` as saved in `settings.json` (missing = default, `null` = off) with `sanitized` for old or hand-edited files and `migrate_defaults` (old defaults → new, by `hotkey_defaults_version`). Defaults F2 (price check), F3 (show/hide overlay), F4 (click-through), ADR 0008.
- `crates/file_log`: pure Rust, no Tauri, only `log`. The app's file logger: `exiled.log` in the app log dir, 1 MiB × 2 files (rotation), UTC timestamps, `Info` by default (`EXILED_LOG=debug` for our crates; third-party crates capped at `Warn`), panics logged. Never log clipboard text that is not an item, nor tokens or keys.
- `crates/log_watcher`: pure Rust, no Tauri, no async runtime. Tails the game's `Client.txt` from the end (backfill of the last 512 KiB to recover the current state, never the whole history), reopening the file with shared read access on each poll; handles truncation, replacement and a missing file. Lines → `Event` (level up, zone entered, area generated with area level; English client only; chat lines cannot fake events) → `Progress`. `spawn` polls on a thread until the handle is dropped. `discover` finds the default Steam (including other libraries in `libraryfolders.vdf`) and standalone locations on Windows. Tests use a synthetic log (`tests/fixtures/`, CRLF kept by `.gitattributes`), no real character names.
- `src-tauri/`: overlay shell (window, tray icon with Show overlay / Settings / Check for updates / Open log folder / Quit, configurable hotkeys for price check, show/hide overlay and click-through registered by `src/hotkeys.rs` (again on save; paused while the settings record a key), clipboard, settings in `settings.json` in the app config dir, logger installed first in `setup` by `src/logging.rs`, Build view commands in `src/builds.rs`: import a pasted PoB code, saved as `build.json` in the app config dir (code only), and price the build on click with `build-price` progress events and cancel; ADR 0006). `src-tauri/src/game_log.rs` starts and stops the `log_watcher` with the **Read game log (Client.txt)** setting (off by default; blank path = auto-discovery) and sends `log-status` events for the level and zone line in the overlay (`get_log_status`). Each hotkey registers on its own; one taken by another app is logged, shown in the tray and in the overlay (`get_hotkey_issues`, `hotkey-issues` event), and never stops the app. `src-tauri/src/capture.rs`: the item text for a price check, with the one Ctrl+C of ADR 0007 on Windows (`SendInput` via `windows-sys`, no Ctrl injected when the player already holds it, foreground window check by title plus class or executable name, clipboard sequence number wait up to 500 ms, then one read); elsewhere, or with the setting off, one clipboard read only. `src/`: Svelte 5 UI, no SvelteKit.
- `src-tauri/src/updater.rs`: auto-update (ADR 0003). Official Tauri updater, Rust-only; checks `https://exiled.denilsonlehner.com/updates/latest.json` at startup and on demand, installs only after the player's click. Releases: `.github/workflows/release.yml` on a `v*` tag, see [`docs/release.md`](docs/release.md); the `release-manager` agent (delehner-core) cuts releases: draft release PR (version bump + CHANGELOG), and after Denilson merges it, the annotated `vX.Y.Z` tag on the merge commit (never deleted, moved or forced), then verifies `latest.json` and the installer URL.
- `data/`: league-versioned game data (bases, mods, weights, crafting rules). Crafting rules live in data, never in code.

## Conventions

- Default hotkeys never use keys players use to move or cast (left-hand cluster, WASD, number row 1–5, Space, PoE 2 default bindings); players may still choose them, with a warning ([ADR 0008](docs/adr/0008-default-hotkeys-off-gameplay-keys.md)).
- Minimal external dependencies (ADR 0004): a crate, npm package or external service enters only when it pays its way, justified in the PR, and [`docs/dependencies.md`](docs/dependencies.md) is updated in the same PR. Craft of Exile is not used at all; crafting probabilities come from our own data (uniform within a mod group, labelled as estimates). poe2scout is the single aggregated price source.

## Verification

```sh
cargo fmt --all --check
cargo clippy --workspace --exclude exiled --all-targets -- -D warnings
cargo test --workspace --exclude exiled
npm run check && npm run build
```

The Tauri app only builds on Windows (or Linux with webkit2gtk); the dev machine is WSL2 without webkit, so app checks run in CI on `windows-latest` (**App: Build**, `app.yml`); the libraries in `crates/` are checked on Linux by **Rust: Libraries** (`rust.yml`). Each runs only when its files change.
