# exiled

Desktop overlay for Path of Exile 2: price check, build guide with build cost, buy-vs-craft guide and a bring-your-own-key LLM assistant that uses those tools.

> **exiled is not affiliated with or endorsed by Grinding Gear Games.** Path of Exile is a trademark of Grinding Gear Games.

## Install

Windows 10 or 11. Download the installer of the latest release, 0.1.0: [`exiled_0.1.0_x64-setup.exe`](https://exiled.denilsonlehner.com/updates/exiled_0.1.0_x64-setup.exe). After that, exiled updates itself (it asks before installing). See [`docs/install.md`](docs/install.md) for setup and usage.

## Status

Early development. What exists today:

- Overlay app (Windows): copy an item in game with Ctrl+C, press Alt+D, and the overlay shows the item and its price. Currency and uniques are priced with [poe2scout](https://poe2scout.com). Prices follow poe2scout's current league without a restart; for the first hours of a new league, the league can be set by hand in the settings.
- Optional rare pricing: normal, magic and rare items are priced with the trade site's unofficial API when turned on in the settings; off by default ([ADR 0002](docs/adr/0002-trade-api-optional.md)). The search can be edited (include or exclude mods, change their values, filter on item level, quality and corrupted) and run again with a click, to compare with a slightly different item ([ADR 0005](docs/adr/0005-trade-search-again-on-click.md)).
- `crates/item_parser`: parses the item text the game puts on the clipboard (Ctrl+C and Ctrl+Alt+C) into a typed model, with fixture tests.
- `crates/pricing`: the price sources (poe2scout and the optional trade API) and the build cost, testable offline with fixtures.
- Optional game log: with **Read game log (Client.txt)** turned on in the settings (off by default), the overlay shows your character's level and the current zone, read from the game's log file.
- `crates/log_watcher`: follows the game's `Client.txt` read-only and turns it into typed events (level up, zone entered, area level).
- `crates/file_log`: the app's file logger (size-capped rotation, timestamps), on top of the `log` crate.
- Build view: paste a Path of Building (PoE 2) export code to see the class, ascendancy, level, skill groups (main skill) and the items per slot. **Price this build** prices every equipped item in three tiers (budget, recommended, ideal) with a total: uniques with poe2scout, the rest with the trade site when it is on, one search at a time within its rate limit, only when you click ([ADR 0006](docs/adr/0006-build-cost-searches-on-click.md)).
- `crates/build`: decodes a Path of Building (PoE 2) build code into a typed build (level, class, passive tree, skills, items, config) and the summary the Build view shows.

See [`docs/plan.md`](docs/plan.md) for the full plan and phases.

## What the app reads (and what it never does)

exiled is strictly read-only and follows the [GGG third-party policy](https://www.pathofexile.com/developer/docs#policy):

- It reads the clipboard **only when you press its hotkey**, once per key press. You copy the item in game with Ctrl+C yourself; exiled never sends keys to the game.
- It never reads game memory, moves the cursor, clicks for you, or modifies game files.
- It searches the trade site (when turned on) only when you press Alt+D or click **Search again** or **Price this build**, never while you type. A build price sends its searches one at a time, within the trade site's rate limit, and can be cancelled.
- It reads the game log (`Client.txt`) only if you turn on **Read game log** in the settings (off by default), read-only and without locking the file, for your level and the current zone. Nothing from it leaves your machine.
- A pasted build code is decoded locally and saved in the app's config folder; build site links (pobb.in, poe.ninja) are never opened.
- Clipboard text that is not a Path of Exile item is discarded and never logged.
- It checks `exiled.denilsonlehner.com` for updates at startup and when you ask, and installs one only after you click "Install and restart". No telemetry.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --exclude exiled --all-targets -- -D warnings
cargo test --workspace --exclude exiled
```

The overlay app (Tauri 2 + Svelte) targets Windows, where the game runs; the library crates (`item_parser`, `pricing`, `build`, `log_watcher`) build and test on any platform.

## License

Not yet licensed (all rights reserved) while the repository is private. Third-party notices are in [`NOTICE`](NOTICE).
