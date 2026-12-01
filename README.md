# exiled

Desktop overlay for Path of Exile 2: price check, build guide with build cost, buy-vs-craft guide and a bring-your-own-key LLM assistant that uses those tools.

> **exiled is not affiliated with or endorsed by Grinding Gear Games.** Path of Exile is a trademark of Grinding Gear Games.

Support: exiled is free; if it helps you, you can [buy me a coffee](https://buymeacoffee.com/delehner).

## Install

Windows 10 or 11. Download the installer of the latest release, 0.1.0: [`exiled_0.1.0_x64-setup.exe`](https://exiledoverlay.com/updates/exiled_0.1.0_x64-setup.exe). After that, exiled updates itself (it asks before installing). See [`docs/install.md`](docs/install.md) for setup and usage.

## Status

Early development. What exists today:

- Overlay app (Windows): hover an item in game and press F2; exiled copies the item (one Ctrl+C to the game) and a small badge next to the mouse shows its name, whether it beats your gear (↑ = ↓) and its price, without opening the overlay; a click on it (or F3) opens the **item view**: the item with buttons to edit the trade filters, check the price, see the trade listings, open the craft guide or buy. By default the key only selects the item; each of those actions can be made automatic in the settings (**When I press the Select item hotkey**, all off by default). Currency and uniques are priced with [poe2scout](https://poe2scout.com); stackables (currency, omens, runes...) with [poe.ninja](https://poe.ninja) when it is reachable (poe2scout is then labelled as an estimate), and you can pin your own price per item. Hotkeys (Select item F2, show/hide overlay F3, click-through F4, and the opt-in vendor search F6, chosen away from the keys you move and cast with) can be changed in the settings ([`docs/install.md`](docs/install.md#hotkeys)). exiled starts with Windows in the tray (**Start with Windows**, on by default) and follows the game: the launcher and the hotkeys only exist while Path of Exile 2 is running.
- Optional rare pricing: normal, magic and rare items are priced with the trade site's unofficial API when turned on in the settings; off by default ([ADR 0002](docs/adr/0002-trade-api-optional.md)). The search can be edited (include or exclude mods, change their values, filter on item level, quality and corrupted) and run again with a click, to compare with a slightly different item ([ADR 0005](docs/adr/0005-trade-search-again-on-click.md)).
- `crates/domain`: the types every feature shares (build targets, prices, craft plans, upgrades, guide steps, agent tools), so the features talk to each other ([architecture](docs/architecture.md)).
- `crates/item_parser`: parses the item text the game puts on the clipboard (Ctrl+C and Ctrl+Alt+C) into a typed model, with fixture tests.
- `crates/pricing`: the price sources (poe2scout and the optional trade API) and the build cost, testable offline with fixtures.
- Optional game log: with **Read game log (Client.txt)** turned on in the settings (off by default), the overlay shows your character's level and the current zone, read from the game's log file.
- `crates/log_watcher`: follows the game's `Client.txt` read-only and turns it into typed events (level up, zone entered, area level).
- `crates/hotkey`: parses and checks hotkeys (refuses clipboard and Windows shortcuts, warns about Path of Exile 2 default keys) and the hotkey settings.
- `crates/telemetry`: opt-in crafting telemetry: records from parsed price checks, crafts detected from two checks of the same item, local learning, batched upload and the server aggregates ([`docs/telemetry.md`](docs/telemetry.md)).
- `crates/file_log`: the app's file logger (size-capped rotation, timestamps), on top of the `log` crate.
- Build view: paste a Path of Building (PoE 2) export code to see the class, ascendancy, level, skill groups (main skill) and the items per slot. **Price this build** prices every equipped item in three tiers (budget, recommended, ideal) with a total: uniques with poe2scout, the rest with the trade site when it is on, one search at a time within its rate limit, only when you click ([ADR 0006](docs/adr/0006-build-cost-searches-on-click.md)). The last result is kept per build and league, shown with its age when you come back (marked stale after 30 minutes); a run stopped by the rate limit or **Cancel** resumes with **Price missing only**, or start over with **Re-price all**.
- Buying: the listings of the trade search (ten at a time, **Load more**) with **Copy whisper** (the seller's whisper text from the trade API goes to your clipboard when you click) and **Open on trade site**. exiled never opens the in-game market and never types or clicks in the game for you: you paste the whisper in the game's chat yourself. The Craft tab's **Buy vs craft** has the same list (**See listings**).
- Wealth view: a chart of your gear value (the last build price, filled in automatically) and the currency you hold over time. exiled can't read your stash (no allowed way exists without an app approved by GGG), so you type your currency counts, or copy a stack in the game and click **Update in Wealth** in the item view (replace or add; optional automation in the settings); counts show when they were last updated. Each league has its own counts and chart, and the view shows only the league selected in the settings. Valued with poe2scout prices of that league; snapshots stay on your computer.
- Currency units: every view with money or a budget (Build cost, Craft, Upgrades, Wealth) has a unit picker (Chaos, Exalted, Divine and other currencies poe2scout prices), remembered per view, with a default in the settings. Budgets are converted once with poe2scout's rates.
- Upgrades view: compare the last checked item with your build's slot, rank upgrades by gain per divine and, for a budget, the slots to invest in first (buy or craft), with the chance the plan fits the budget. Uses only what the app already has: no new trade search.
- `crates/upgrades`: slot comparison, ranking and the build-wide budget plan (knapsack with resistance and attribute caps), pure Rust.
- Vendor helper: in the Upgrades view, **Copy** a search made from your build (**Upgrades for my build** or **Good crafting bases**, terms you can turn off, within the game's 250-character limit) and paste it in a vendor's search box: the game highlights the matching items. A price check on any item (vendor items included) adds a **For your build** line: upgrade for a slot, good crafting base, useful or not useful, with the reason. exiled never types into the game.
- Loot filter (Upgrades → **Loot filter**): start from your own `.filter` (read-only, from a folder you confirm once) or from NeverSink's PoE 2 filter (MIT, downloaded from GitHub only when you click, with his credits), and exiled adds blocks at the top of a copy: your build's bases and item classes, price tiers from poe2scout, and an optional, conservative **hide useless** (Normal/Magic gear of classes your build does not wear; off by default). **Save filter** writes a NEW `exiled - <name>.filter` through a Save dialog; your original is never changed, and you pick the new filter in Options → Game → Item Filter and reload it yourself. **Open FilterBlade** opens NeverSink's editor in your browser (exiled sends it nothing; you can upload the saved `.filter` there). GGG's Item Filters API (OAuth) is planned for 1.1. `crates/filter`: the lossless filter parser, generator and composer, pure Rust.
- `crates/guide`: the build guide: passives (in order, life, defence and the main skill's damage first, with Grinding Gear Games' official passive tree data), gems and gear by level from the imported build, and where you are in it; the gear for your level comes from `crates/upgrades` (`progression`).
- Craft view: from a price check (**Craft this**) or a Build view slot (**Craft**), the cheapest ways to craft the item with mean, p50/p90, chance within a budget and the steps, and buy vs craft against the build or trade price; estimates from the game data, no trade request unless you click **Search buy price** ([`docs/install.md`](docs/install.md#craft-plans-buy-vs-craft)).
- `crates/agent`: the assistant: Anthropic's Messages API with your own key (BYOK), streaming, and the tool loop over the shared agent tools (at most one trade search per question), tested offline with a fake provider.
- `crates/build`: decodes a Path of Building (PoE 2) build code into a typed build (level, class, passive tree, skills, items, config) and the summary the Build view shows.

See [`docs/plan.md`](docs/plan.md) for the full plan and phases. What the app does, requirement by requirement, is specified with OpenSpec in [`openspec/specs/`](openspec/specs/); work in progress is in [`openspec/changes/`](openspec/changes/).

## What the app reads (and what it never does)

exiled is strictly read-only and follows the [GGG third-party policy](https://www.pathofexile.com/developer/docs#policy):

- It reads the clipboard **only when you press its Select item hotkey** (or, with it on, the vendor search hotkey, to put your clipboard back), once per key press.
- The only key it ever sends to the game is **one Ctrl+C** when you press the Select item hotkey, so the game copies the item under your mouse, and only while Path of Exile 2 is the window in front. No other key, no repeats, no timers ([ADR 0007](docs/adr/0007-one-key-price-check.md)). Turn off **Copy the item for me** in the settings to press Ctrl+C yourself instead.
- With **Inventory icons** on (the default), while the game runs, exiled notices when you press the game's inventory key (I) to show its icons over the inventory. It only notices that key and Escape go down: the key still reaches the game, nothing is sent and no other key is looked at ([ADR 0012](docs/adr/0012-passive-inventory-key.md)).
- The one exception is the **Vendor search hotkey** (off by default, [ADR 0010](docs/adr/0010-vendor-search-hotkey.md)): with it on, one press of its key (F6) while the game is in front sends **Ctrl+F, Ctrl+A and Ctrl+V once each** to fill the game's search box with exiled's own search text, then puts your clipboard back. Nothing else, no repeats, no timers, no Enter.
- It never reads game memory, moves the cursor, clicks for you, or modifies game files. It writes in a game folder only two kinds of new file, only when you click and confirm a Save dialog: a `.build` for the in-game Build Planner (**Save .build** in the guide) and a `.filter` loot filter (**Save filter**, Upgrades → Loot filter). It reads your filter folder, read-only, only after you confirm it, and never selects or reloads a filter in the game for you: you pick it in Options → Game → Item Filter.
- It searches the trade site (when turned on) only on your click (**Check price**, **Listings**, **Load more**, **Search again**, **Price this build**, **See listings** in Craft) or, if you turned it on in **When I press the Select item hotkey**, when you press the Select item hotkey; never while you type. Buying only copies the seller's whisper (to the clipboard, when you click) or opens the trade site in your browser: nothing is typed or sent to the game. A build price sends its searches one at a time, within the trade site's rate limit, and can be cancelled.
- It reads the game log (`Client.txt`) only if you turn on **Read game log** in the settings (off by default), read-only and without locking the file, for your level, the current zone and to keep your passive tree up to date. Nothing from it leaves your machine, except your level, class and zone to the assistant's AI provider if you also turn on **Share level and zone with the AI provider** (off by default), the names of your last passive changes only if you also turn on **Share passive changes with the AI provider** (off by default, separate), and, only if you accept the **Gameplay** toggle of the telemetry terms (off by default), level-ups, areas, time per act, deaths and passive node numbers as numbers to our server (never names or chat; see [`docs/telemetry.md`](docs/telemetry.md)).
- The assistant (**Assistant** tab) runs only when you send it a question, with your own Anthropic API key, kept in the Windows Credential Manager. Each question sends your message, your build and the items and prices it looks up to Anthropic. It searches the trade site at most once per question, and only if you turn on **Let the assistant search trade** (off by default).
- A pasted build code is decoded locally and saved in the app's config folder; build site links (pobb.in, poe.ninja) are never opened. The last build price (`build-price.json`, keyed by a hash of the code) and the wealth snapshots (`wealth.json`) are saved there too and never leave your machine.
- Clipboard text that is not a Path of Exile item is discarded and never logged.
- It shows game icons (currencies, the base unit, items) from GGG's CDN, `web.poecdn.com`, at the image addresses GGG's trade site and poe2scout return. It fetches an image only for a view that shows it, one plain HTTPS request per image; the request carries the image's address and the app's version, like any web request, so GGG's CDN sees your IP address. Nothing about your items, account or prices is sent. With the trade setting on, it also reads the trade site's static item list once per session (no search) for icon addresses. Images are kept in the app's cache folder (at most 32 MB, least recently used removed first), and when one is not available the app shows the text name or the SVG icon instead.
- It checks `exiledoverlay.com` for updates at startup and when you ask, and installs one only after you click "Install and restart". The first time you open the build guide it downloads the passive tree data from the same site (checked against a hash built into the app).
- Telemetry is off by default. The **Share anonymous item data to improve crafting odds** box sends parsed item data from your price checks (class, base, item level, rarity, modifier stat text without numbers; never item names, values, account, character, clipboard text or the game log) only after you accept its terms, and you can turn it off or request deletion at any time ([`docs/telemetry.md`](docs/telemetry.md)). Without it, crafting odds use only data on your computer.

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --exclude exiled --all-targets -- -D warnings
cargo test --workspace --exclude exiled
npx --yes @fission-ai/openspec@2.2.0 validate --all --strict --no-interactive
```

A behavior change starts as an OpenSpec change in `openspec/changes/`; see the "Specs (OpenSpec)" section of [`CLAUDE.md`](CLAUDE.md).

The overlay app (Tauri 2 + Svelte) targets Windows, where the game runs; the library crates (`domain`, `item_parser`, `pricing`, `build`, `log_watcher`, `hotkey`, `file_log`, `telemetry`) build and test on any platform.

## License

exiled is released under the [MIT License](LICENSE). Third-party notices are in [`NOTICE`](NOTICE).

The MIT License covers this repository's code only. Path of Exile and Path of Exile 2, their game data and trademarks belong to Grinding Gear Games, and exiled is not affiliated with or endorsed by Grinding Gear Games; the game data the app uses is not stored here (see [`data/README.md`](data/README.md)).
