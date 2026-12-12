# data

League-versioned crafting data, one folder per league (`data/<league>/`), read by `crates/crafting` (`League::load` in `crates/crafting/src/loader.rs`; `League::folders` takes only folders whose `manifest.json` names a league). Crafting rules live in data, not in code. The build guide's passive tree has its own folder, `data/passive-tree/` (manifest with hashes and README; see there). Attribution for all game data: [`NOTICE`](NOTICE).

**Of the leagues, only `data/synthetic/` is in git.** It is a made-up test league (numbers invented, mod texts in the game's wording so real Ctrl+C captures map onto it) used by the tests and bundled with the app as the offline fallback. Real leagues are derived from the game files, which belong to Grinding Gear Games (`NOTICE`): they are generated locally, gitignored (`/data/*/` except `synthetic` and `passive-tree`), and distributed to the app as published bundles (below).

| File | Written by | Holds |
|---|---|---|
| `manifest.json` | `cargo xtask crafting-data` | league, game version, extraction date, sources with their pinned commit, attribution |
| `bases.json` | xtask | item classes and released bases with their tags (equipment, jewels, flasks and charms, waystones and tablets; relics are not in the data) |
| `mods.json` | xtask | prefixes and suffixes (regular, crafted, desecrated; plus the `<Family>Influence…` mods a rune lets roll, weighted on a tag no base has): id, affix name, display text (`#` for values), groups, mod type, source tier, required level, stat ranges, spawn weights, mod tags (desecrated mods also carry `ulaman`/`amanamu`/`kurgal`) |
| `pools.json` | xtask | per class: mod types and their tiers, lowest level first (an index, checked by the tests) |
| `rules.json` | copied from `xtask/rules/<league>/`, by hand | affix caps (per class too: jewels 2+2; flasks and charms are magic-only, 1+1 and no rare, so no method that makes a rare is ever offered for them), per-class excluded methods (`class_excluded_methods` with a source note: Fracturing Orb on waystones and tablets), one crafted / one desecrated mod, the operations each currency runs; every entry cites its source |
| `currencies.json` | same | each currency: name (as poe2scout prices it), operation, minimum modifier level of Greater/Perfect orbs |
| `essences.json` | same | each essence: operation and guaranteed mod per item kind |
| `omens.json` | same (optional) | each crafting omen: the currencies it alters (`applies_to`) and how (`modifiers`: side only, count, lowest level, desecrated only, fill a side first, Abyssal tag, reroll the reveal) |
| `weights.json` | optional | our own observed weights (`WeightsFile` in `crates/crafting/src/weights.rs`); absent = estimate |

The loader turns a folder into the engine's `Dataset`: every mod with its kind (regular, crafted, desecrated), `limits` from `rules.json` (one crafted, one desecrated), per-class caps into `classes[].rarities` and the omens of `omens.json` (each `applies_to` must name a currency of the league).

## Generating a league

The hand-written inputs live in `xtask/rules/<league>/`: `league.json` (league name, RePoE commit, extraction date, `dat_patch` and the SHA-256 pins of its essence tables, `dat_tables`), `rules.json`, `currencies.json`, `essences.json`.

```sh
cargo xtask crafting-data --id conquerors-of-wraeclast [--out data/conquerors-of-wraeclast] [--repoe-dir <dir>] [--date YYYY-MM-DD]
cargo test -p crafting --test league_data
```

The xtask downloads the pinned [RePoE PoE 2 export](https://github.com/repoe-fork/poe2) (commit in `league.json`; Conquerors of Wraeclast: `9f756c1867074254dee86eeb2b1c000653d588ba`, game 1.0.0.2.4) into `~/.cache/exiled-xtask/`, or reads `--repoe-dir`, writes the four generated files (pretty-printed, stable order) and copies the hand-written ones (`rules.json`, `currencies.json`, `essences.json`, `omens.json`). Conquerors of Wraeclast models the basic orbs and their Greater/Perfect versions, the Fracturing Orb, Hinekora's Lock, the Abyssal bones (desecration reveals regular and Abyssal mods: `with_regular`) and the crafting omens; its essences come from the game tables: `cargo xtask crafting-data --id conquerors-of-wraeclast --essences fetch` (or `crafting-publish --essences fetch`) exports `Essences`, `EssenceMods` and `EssenceTargetItemCategories` of the league's `dat_patch` (`league.json`) from GGG's patch CDN with the pinned `pathofexile-dat` tree of `xtask/dat/package-lock.json` (`npm ci --ignore-scripts`, then `npx --no-install`; Node needed; config in `xtask/dat/config.json`, export cached beside the xtask cache in `dat/<patch>/`, never committed; the three tables must match the SHA-256 pins of `league.json` `dat_tables`, or the build fails) and writes `essences.json` (one method per essence, `essence` or `perfect_essence`, its mod per item class; only the plain essences, Lesser to Perfect: the corrupted essences and the Verisium Alloys of the same table are left out until their use is confirmed; tables that yield no essence or no perfect essence fail the build); `--essences <dir>` reads an existing export. Without the flag the hand-written `essences.json` (empty) is copied. The release and **App: Data** workflows build with `--essences fetch`. With the folder present, the `league_data` tests check it too; without it, the real-data tests say they were skipped. Release timings on the real pool: `cargo test -p crafting --release --test league_data -- --ignored --nocapture`.

A new league or patch: add or edit `xtask/rules/<league>/` (new pin, new `extracted` date, rules from the patch notes) in a PR; the data itself is never committed. The folder's `league` must be the poe2scout league name (the app picks the bundle by it), and an ended league's folder is removed: GGG's patch CDN drops old patches' bundles, so its `dat_patch` stops exporting and `crafting-publish` (every folder) would fail. Pick `dat_patch` as the game version of the RePoE commit (`version.txt`) so the essence mods match `mods.json`; `https://ggpk.exposed/version?poe=2&live` gives the live patch, and `https://patch-poe2.poecdn.com/<patch>/Bundles2/_.index.bin` must answer. Run `--essences fetch` once with empty `dat_tables` and pin the SHA-256 of the three exported tables in `<cache>/dat/<patch>/tables/English/`. If the release or **App: Data** job "Build crafting league data" fails with "Failed to fetch … from CDN", the pinned patch was dropped: re-pin as above (that job does not block the app installer). Source evaluation, license and the planned extraction of essences and omens: [`docs/research/crafting-data.md`](../docs/research/crafting-data.md).

## Publishing

`cargo xtask crafting-publish --out <dir>` generates every league of `xtask/rules/`, packs each into one JSON bundle (`{"format":1,"id":…,"files":{"manifest.json":…,…}}`), checks it the way the app will (hash, loader, engine) and writes:

- `<dir>/<league>/<sha256>.json`: the bundle (`essences.json` and `omens.json` optional), named by its SHA-256 (same inputs, same bytes, same name);
- `<dir>/index.json`: `{"format":1,"leagues":[{"id","league","game_version","path","sha256","size"}]}`.

On every release tag, the **Build crafting league data** job of the release workflow (`.github/workflows/release.yml`, [`docs/release.md`](../docs/release.md); no environment, no credentials) runs it with `--locked`, and the **Publish crafting league data** job (release role, nothing compiled) only downloads the result and uploads it to `s3://<site bucket>/updates/crafting-data/`: bundles first (immutable, cached a year), `index.json` last (`no-cache`), then invalidates `/updates/crafting-data/index.json`. Same bucket and distribution as `updates/latest.json`; static files only.

Between releases, **App: Data** (`.github/workflows/data.yml`, from `main`, by hand or weekly) runs the same build and upload with the narrower `data` environment and role (only `updates/crafting-data/` and `updates/data/`), so new rules or pins reach players without a new app version ([`docs/release.md`](../docs/release.md#publishing-data-without-a-release)).

## In the app

`crafting::remote::LeagueStore` (no network in the crate: the app passes an HTTPS `Fetch`, off the UI thread) reads `https://exiledoverlay.com/updates/crafting-data/index.json`, reuses the cached bundle whose hash the index names, else downloads it (size limited to what the index says), checks size, SHA-256, format, league id, loader and engine, then caches it (`<cache>/<league>/<sha256>.json`, last two kept). On any failure it falls back to the newest cached bundle that still verifies, then to `data/synthetic/` bundled with the app, and reports which one it used and why (`DataOrigin`), so the UI can say the figures are stale or synthetic.

## Item text dictionaries

For item text copied from a game client in another language (`crates/item_parser/src/lang.rs`). `cargo xtask item-text --out <dir> [--from <dir>] [--date YYYY-MM-DD] [--dat fetch|<tables dir>]` reads the public data lists (`/api/trade2/data/{stats,items,static,filters}`) of the English trade site and of each language in `xtask/rules/item-text/<code>.json`, caches them in `~/.cache/exiled-xtask/item-text/<date>/` (one request a second), pairs them (stats and static items by id, uniques and bases by position, rarity words and labels from the filters). With `--dat fetch` it also exports the game's own `ClientStrings` and `ItemClasses` tables in each language (`dat_language` in the rules) for the newest league's `dat_patch`, with the same `npx pathofexile-dat` as the essences, into `~/.cache/exiled-xtask/dat/<patch>/item-text/`: they give the clipboard's real words (rarity values, "Item Level", "Corrupted", the `{ Prefix Modifier … }` headers) and class names by row id. It writes `<dir>/<code>/<sha256>.json` plus `<dir>/index.json` (`format`, `generated`, per language: realm, supported, path, SHA-256, size and rarity words). The release and **App: Data** workflows publish them under `updates/data/item-text/` (files first, immutable; `index.json` last, no cache); the app reads the index at start and downloads only the language it needs. Never committed: the text is Grinding Gear Games'. Research and what is not covered: [`docs/research/game-client-languages.md`](../docs/research/game-client-languages.md).

## Rules

- Every file states its source and league; hand-written rules cite the in-game text or patch note.
- The game files carry no real spawn weights (only 1 or 0): every probability is an estimate and the UI shows it as one.
- Only the fields the engine needs, nothing else from the game, no Craft of Exile, PoE2DB or wiki content, and taken down if GGG asks.

Format of the engine's input after loading: `Dataset` in `crates/crafting/src/data.rs`; synthetic examples are `data/synthetic/` and `crates/crafting/tests/fixtures/*.json`.
