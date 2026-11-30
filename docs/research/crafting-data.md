# Crafting data and mechanics (research, 2026-11-30)

Research for Phase 4 of [`docs/plan.md`](../plan.md) (buy vs. craft, expected cost, step-by-step guide). Answers three questions: where the mod data comes from, what the current crafting rules are, and how to turn both into `data/` for a `crates/crafting` engine. Craft of Exile is out of scope entirely ([ADR 0004](../adr/0004-minimal-external-dependencies.md)).

Pages and repositories were read on 2026-11-30, against game version **0.5.5.10** (league *The Forbidden Rites*). Quotes are exact unless marked otherwise; anything not confirmed from a primary source is flagged **Unconfirmed**. Path of Exile 2 1.0 ships on 2026-12-11 and its patch notes are not out yet: re-check section 2 and re-run the pipeline after that.

## Summary

- **Mod weights do not exist in the PoE 2 game files.** Every source built on the game files shows spawn weights that are only 1 (can spawn) or 0 (cannot). PoE2DB says it outright: "Modifier weight information cannot be obtained from game files." So the game data gives us **eligibility**, not frequency. Weights stay an estimate (uniform, per ADR 0004) until we collect our own observations.
- **Recommended source: the RePoE PoE 2 export** (`repoe-fork/poe2`, pinned by commit), plus our **own extraction** of the few raw tables RePoE does not export (essences, tiered currency minimum levels, omens) with `pathofexile-dat` (MIT) and `dat-schema` (MIT) from GGG's patch CDN. Both run in a dev-only pipeline; nothing is fetched at runtime.
- **License verdict:** no source grants a license to the game data; it belongs to GGG, and GGG's Terms of Use do not permit redistribution. Shipping a small derived JSON (ids, numbers, mod text) is what every major PoE 2 tool already does (Path of Building, Exiled Exchange 2, RePoE, PoE2DB, the wiki), so it is acceptable **with conditions** (non-commercial, minimal fields, no art or audio, attribution, removal on request). PoE2DB and poe2wiki content is CC BY-NC-SA 3.0 and must not be copied into `data/`.
- **Mechanics:** documented per currency in section 2. Notable for the engine: the **Recombinator has been disabled since 0.5.0** (this corrects [policies-and-data-sources.md](policies-and-data-sources.md#5-crafting-mechanics-current-patch-for-phase-4)); items allow **one crafted and one desecrated modifier**; Greater/Perfect orbs set a **minimum modifier level** (Transmutation/Augmentation 44/70, Regal/Exalted/Chaos 35/50).
- **1.0:** only "Reforging" is official (replace chosen modifiers with new, fractured, random ones). Treat everything else as unknown until the notes arrive.

## 1. Mod data sources

### 1.1 What the game files contain (and what they do not)

The client ships `.datc64` tables inside bundles; `poe-tool-dev/dat-schema` (MIT, pushed 2026-11-29, https://github.com/poe-tool-dev/dat-schema) documents their columns. Tables relevant to crafting that are valid for PoE 2 in the current schema (`schema.min.json` from the `latest` release, version 7):

| Table | Gives us |
|---|---|
| `Mods` | id, `Level` (required item level), `Domain`, `GenerationType` (prefix/suffix/…), `Families` (mod groups, i.e. exclusivity), stats and min/max values, `SpawnWeight_Tags`/`SpawnWeight_Values`, `ImplicitTags`, `IsEssenceOnlyModifier` |
| `ModFamily`, `ModType` | group ids; mod type (tiers of the same mod share a type) |
| `BaseItemTypes`, `ItemClasses`, `Tags` | bases, item classes, base tags that the spawn weight tags match |
| `Essences`, `EssenceMods`, `EssenceTargetItemCategories` | each essence's tier, `Perfect` flag, the mod it adds per target item category (and `OutcomeModWeights` for essences with several outcomes) |
| `TieredCurrency` | `MinimumModLevel` per Greater/Perfect currency |
| `CurrencyItems` | the in-game description of each currency (text only, not the rule) |
| `Omens`, `RecombinableClasses`, `CustomAddModCurrency` | omen items; recombinable classes; currencies that add a fixed mod |

What is **not** in the files:

- **Real spawn weights.** In RePoE's export of 0.5.5.10, all 3,329 non-zero spawn weights on the 1,662 item prefixes/suffixes that can spawn are exactly `1`. Path of Building's PoE 2 export (`src/Data/ModItem.lua`, "Export 0.5.5 data", 2026-09-10) has the same `weightVal = { 1, …, 0 }` pattern, e.g. `["IncreasedLife1"] = { … level = 1, group = "IncreasedLife", weightKey = { "body_armour", …, "default", }, weightVal = { 1, 1, 1, 1, 1, 1, 1, 1, 0 } … }`. PoE2DB (https://poe2db.tw/us/Body_Armours_str, read 2026-11-30): "Modifier weight information cannot be obtained from game files." **Conclusion: weights from the game files are eligibility flags, nothing more.** Desecration weights are equally unknown.
- **Currency rules.** How an orb behaves is game code, not data. The tables only carry the description text and the minimum modifier level, so the rules in `data/` are written by hand from the in-game text and patch notes (section 2), each with its source.

### 1.2 Candidates

| | RePoE PoE 2 export | Own extraction (`pathofexile-dat` + `dat-schema`) | Path of Building PoE 2 data | PoE2DB | poe2wiki Cargo |
|---|---|---|---|---|---|
| Where | https://github.com/repoe-fork/poe2 (`data/*.json`), served at https://repoe-fork.github.io/poe2/ | https://github.com/SnosMe/poe-dat-viewer/tree/master/lib (npm `pathofexile-dat` 16.0.1), schema above, game bundles from `https://patch-poe2.poecdn.com/<version>/Bundles2/…` | https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2 `src/Data/*.lua` | https://poe2db.tw | https://www.poe2wiki.net (`api.php?action=cargoquery`) |
| Mods (ids, text, ranges, ilvl, prefix/suffix, groups, tags) | Yes: `mods.json` (16,911 mods; 2,586 item prefixes/suffixes) with rendered `text`, `stats` min/max, `required_level`, `groups`, `spawn_weights`, `implicit_tags`; `mods_by_base.json` already lists, per item class and base tag set, each mod type's tiers and their level | Yes, all raw columns; mod **text** must be rendered from the stat description files ourselves (the hard part RePoE already does) | Yes (Lua tables, `ModItem.lua`, `Essence.lua`) | Yes (HTML pages) | Partially (`mods` table) |
| Bases | `base_items.json` (tags, class, drop level, properties) | Yes | Yes (`Bases/`) | Yes | Yes |
| Essences / tiered currency / omens | **No** `essences.json` for PoE 2 (only in the PoE 1 export); no tiered currency table | Yes (tables listed in 1.1) | `Essence.lua` | Yes (pages) | Partially |
| Desecrated mods | Yes (`domain: "desecrated"`, 396 non-map mods, tagged `ulaman_mod`/`amanamu_mod`/`kurgal_mod`) | Yes | Partially | Yes | Partially |
| Real weights | No (all 1) | No (all 1) | No (all 1) | No (says so) | No |
| Update speed | Bot exports per game version: "Export 0.5.5.10" 2026-11-19, re-runs on 11-26 and 11-29 | As soon as the schema catches up with the patch (schema repo pushed 2026-11-29); we choose when | Manual export PRs: 0.5.5 data on 2026-09-10, about a week after 0.5.5 (2026-09-02) | Usually same day (observed, not documented) | Volunteer edits; days to weeks |
| License of the tool/code | MIT (code); `LICENSE.md`: "Contents of generated files (all files in the `data` directory) are owned by Grinding Gear Games and shall not be used or published without being in accordance with their terms of use." | `pathofexile-dat` MIT (`lib/package.json`), `dat-schema` MIT; PyPoE alternative is GPL-3.0 | MIT (code); data is GGG's | Site content CC BY-NC-SA 3.0 "unless otherwise noted" (https://poe2db.tw/us/General_disclaimer); no API or export | CC BY-NC-SA 3.0 (https://www.poe2wiki.net/wiki/Path_of_Exile_2_Wiki:General_disclaimer) |
| Automation | Easy: fixed JSON files, pinned by commit | Medium: Node CLI with a `config.json`; we join tables ourselves | Hard: Lua source, not meant as an API | Not possible cleanly: no API, HTML only | Blocked: on 2026-11-30 `api.php` answers every non-browser request with an Anubis bot challenge (verified with `curl`) |
| Verdict | **Primary** | **Secondary**, for the tables RePoE lacks; fallback if RePoE stops | Reference only (read to cross-check, never copied: ADR, NOTICE) | Manual cross-check only | Manual cross-check only |

Other options checked: `poe-tool-dev/latest-patch-version` (https://github.com/poe-tool-dev/latest-patch-version) gives the current patch string for the CDN; `ggpk.discussion` (MIT, stale since 2020) is background reading. Exiled Exchange 2 ships `items.ndjson`/`stats.ndjson` for trade, not crafting data.

### 1.3 License and GGG policy

GGG's Terms of Use (https://www.pathofexile.com/legal/terms-of-use-and-privacy-policy, read 2026-11-30):

> "Grinding Gear Games grants you a limited licence ("Licence") for the purpose of accessing, as applicable downloading, and making use of the Website, Materials and Services […] for your own personal and non-commercial use in accordance with these Terms of Use."
>
> "Adapt, reproduce, store, distribute, print, display, publish or create derivative works from any part of the Website, Materials or Services other than in accordance with the Licence."
>
> "Modify or adapt (including through third parties and third-party tools) the game client or its data, other than in the normal course of PoE gameplay as permitted in accordance with the Licence."
>
> "Reverse engineer, de-compile or disassemble the Website, Materials or Services or seek to establish the technical processes, operations and communication protocols […]"

Developer policy (https://www.pathofexile.com/developer/docs#policy): "As a general rule, we cannot allow our Intellectual Property to be used to generate commercial revenue. This includes creating and selling physical items, or copying our assets to make other games." The heading "Executable apps that interact with the game or game files" says "This behaviour is strictly against our Terms of Use (sections 7b, 7c, 7i)."

Reading:

- **Nothing grants a license to the game data.** RePoE says so explicitly (quote above). Reading game tables is not "modifying" the client (7b), but the text does not bless extraction or redistribution either.
- **Established practice:** Path of Building (PoE 2) ships mod, essence and base tables generated from the game files in its MIT repository; RePoE, PoE2DB, poe2wiki and Exiled Exchange 2 publish data derived from them. As of 2026-11-30 all of them are public. That is tolerance, not permission; this is our reading, not legal advice.
- **The pipeline does not touch a player's game.** It runs on a developer machine (or a manually triggered job), downloads RePoE's JSON or the official patch bundles, and writes `data/`. The shipped app only reads our JSON. The "interact with the game or game files" heading concerns apps running alongside the game; the overlay's non-negotiables (no client file changes, no memory reads) are untouched.
- **CC BY-NC-SA content (PoE2DB, wiki) stays out of `data/`:** its ShareAlike clause would attach to our files, and scraping them is impractical anyway.

**Verdict: we can ship a derived, versioned JSON in `data/`** under these conditions:

1. Non-commercial (the app is free; no paywall on crafting data).
2. Only the fields the engine needs: ids, levels, groups, tags, stat ranges, mod text. No art, audio, flavour text or unrelated tables.
3. Attribution: `data/README.md` and `NOTICE` say the data is derived from Path of Exile 2 game files, belongs to Grinding Gear Games, and was obtained through RePoE / `pathofexile-dat`.
4. Taken down promptly if GGG asks.
5. No Craft of Exile, PoE2DB or wiki content.

## 2. Crafting mechanics (0.4–0.5, as of 0.5.5)

### 2.1 Sources

- 0.4.0 notes, posted 2025-12-04: https://www.pathofexile.com/forum/view-thread/3883495
- 0.5.0 notes, posted 2026-05-21: https://www.pathofexile.com/forum/view-thread/3932540
- 0.5.5 notes, posted 2026-09-02: https://www.pathofexile.com/forum/view-thread/4000864 (no crafting rule changes; Essence Atlas option "Doryani's Refined Formula" replaced by "Archaic Corruption")
- Current item texts as shown by PoE2DB (from the game's `CurrencyItems` descriptions): https://poe2db.tw/us/Stackable_Currency, https://poe2db.tw/us/Omen, https://poe2db.tw/us/Essence, https://poe2db.tw/us/Desecrated_Modifiers, https://poe2db.tw/us/Vaal_Orb (read 2026-11-30). Only the in-game wording is used; no PoE2DB content goes into `data/`.

### 2.2 Affix caps

| Rarity | Explicit modifiers |
|---|---|
| Normal | 0 |
| Magic | up to 1 prefix + 1 suffix |
| Rare (equipment) | up to 3 prefixes + 3 suffixes |
| Rare (basic jewel) | up to 2 prefixes + 2 suffixes (poe2wiki "Item rarity" via search extract; **Unconfirmed** verbatim, the wiki blocks fetching) |

Extra limits since 0.5.0: "All crafted modifiers are now guaranteed, but items can only have 1 crafted modifier at a time. Desecrated modifiers no longer count as crafted modifiers, but items are limited to 1 Desecrated modifier." Fractured mods count toward the caps and are never removed.

### 2.3 How a random modifier is chosen (engine model)

The game does not document the algorithm; this is the model the engine should implement, labelled as such:

1. Candidates: mods in the `item` domain with the needed `generation_type` (prefix/suffix with a free slot of that kind).
2. Eligible on the base: the first tag in the mod's `spawn_weights` list that the base has decides; weight 0 excludes it (e.g. `IncreasedLife12`/`13` only on `body_armour`). RePoE's `mods_by_base.json` already resolves this per base tag set.
3. `required_level` ≤ item level.
4. `required_level` ≥ the currency's minimum modifier level, for Greater/Perfect versions (table below; the in-game line is "Minimum Modifier Level: N").
5. Group exclusivity: no mod whose group is already on the item.
6. Pick one by weight. Real weights are unknown (1.1), so the engine uses **uniform per eligible mod** by default and shows the result as an estimate with a range; a `weights` file can override per mod type/tier when we have our own observations (ADR 0004).

Uniform per tier overstates high tiers (in PoE 1, top tiers carry far lower weights). The guide should therefore prefer deterministic steps (essences, omens, alloys) and present probabilistic ones as ranges, e.g. computed under uniform weights and under a "lower tiers likelier" sensitivity model.

### 2.4 Currencies

Texts from the game (via PoE2DB) unless noted. "Min level" = minimum modifier level of the Greater / Perfect version.

| Currency | Effect | Min level (Greater / Perfect) | Notes |
|---|---|---|---|
| Orb of Transmutation | "Upgrades a Normal item to a Magic item with 1 modifier" | 44 / 70 | Greater lowered from 55 to 44 in 0.5.0 |
| Orb of Augmentation | "Augments a Magic item with a new random modifier" | 44 / 70 | Needs a free slot (magic: 1+1) |
| Regal Orb | "Upgrades a Magic item to a Rare item, adding 1 modifier" | 35 / 50 | |
| Exalted Orb | "Augments a Rare item with a new random modifier" | 35 / 50 | |
| Chaos Orb | "Removes a random modifier and augments a Rare item with a new random modifier" | 35 / 50 | Whether the removed mod's group can return at once: **Unconfirmed** |
| Orb of Alchemy | "Upgrades a Normal or Magic item to a Rare item with 4 random modifiers" | — | Prefix/suffix split random unless an omen applies |
| Orb of Annulment | "Removes a random modifier from an item" | — | Never fractured mods |
| Divine Orb | "Randomises the numeric values of modifiers on an item" | — | Values only, never tiers |
| Fracturing Orb | "Fracture a random modifier on a rare item with at least 4 modifiers, locking it in place." | — | Since 0.5.0 gated behind Atlas passives ("Some items and content now require you to specialise in them through Atlas Passive Skills including Exceptional Items, Fracturing Orbs, …") |
| Vaal Orb | "Modifies an item unpredictably and Corrupts it" | — | Item domain has 125 corrupted outcome mods (PoE2DB); outcome odds **Unconfirmed**; "Corrupted items cannot be modified again." Omen of Corruption "can no longer be obtained" (0.5.0) |
| Hinekora's Lock | "Allows an item to foresee the result of the next Currency item used on it." "Modifying the item in any way removes the ability to foresee." | — | Turns one roll into a decision point in the guide |
| Alloys (13, 0.5.0) | "Removes a random modifier and augments a Rare item with a new guaranteed modifier"; 0.5.0: "These items add various new crafted modifiers to items by replacing an existing modifier, similar to Perfect Essences." | — | Result is the item's one crafted mod |
| Liquid Emotions (jewels, 0.5.0) | "These work similarly to greater essences, each having a set of specific mods that will replace a random existing mod on the item." | — | Jewels only |

### 2.5 Essences

| Kind | Effect |
|---|---|
| Lesser, normal, Greater | "Upgrades a Magic item to a Rare item, adding a guaranteed modifier" |
| Perfect | "Removes a random modifier and augments a Rare item with a new guaranteed modifier" |
| Corrupted (Hysteria, Delirium, Horror, Insanity, Abyss) | Perfect-style text; slot-specific special outcomes (e.g. Essence of the Abyss adds the Mark of the Abyssal Lord) |

The guaranteed mod depends on the essence and the target item category (`EssenceMods`). Omens of Dextral/Sinistral Crystallisation: "your next Perfect or Corrupted Essence will remove only Suffix/Prefix modifiers". Values changed across patches (e.g. 0.5.0: Perfect Essence of Battle "+3 to Level of all Attack Skills on Two Hand Melee Weapons or Crossbows (previously +5)"), which is why essence data must come from the tables of the same patch.

### 2.6 Omens (crafting)

One omen in the inventory alters the next matching currency. Effects (game text):

| Omen | Next … |
|---|---|
| Sinistral / Dextral Exaltation | "Exalted Orb will add only prefix / suffix modifiers" |
| Greater Exaltation | "Exalted Orb will add two random modifiers" |
| Homogenising Exaltation / Coronation | "will add a Modifier of the same type as an existing Modifier" (disabled from dropping in 0.4.0; Currency Exchange in Standard only since 0.5.0) |
| Catalysing Exaltation | "Exalted Orb will consume all Catalyst Quality to increase the chance of the corresponding type of Modifier" (magnitude **Unconfirmed**) |
| Sinistral / Dextral Coronation | "Regal Orb will add only prefix / suffix modifiers" |
| Sinistral / Dextral Alchemy | "Orb of Alchemy will result in the maximum number of prefix / suffix modifiers" |
| Whittling | "Chaos Orb will remove the lowest level modifier" |
| Sinistral / Dextral Erasure | "Chaos Orb will remove only prefix / suffix modifiers" |
| Greater Annulment | "Orb of Annulment will remove two modifiers" |
| Sinistral / Dextral Annulment | "Orb of Annulment will remove only prefix / suffix modifiers" |
| Light | "Orb of Annulment will remove only Desecrated modifiers" |
| Sanctification | "Divine Orb used on a Rare item will Sanctify it" (0.5.0: "Sanctifying an item now multiplies each modifier value based on the current value, instead of randomising values.") |
| Blessed | "Divine Orb will only reroll Implicit Modifiers" |
| Sinistral / Dextral Crystallisation | see essences |
| Sinistral / Dextral Necromancy | "Desecration attempt will add only prefix / suffix modifiers" |
| Sovereign / Liege / Blackblooded | "Weapon or Jewellery Desecration attempt will guarantee a random Ulaman / Amanamu / Kurgal modifier" |
| Abyssal Echoes | "the next time you reveal Desecrated modifiers you can reroll the options once" |
| Putrefaction | next desecration replaces all modifiers with up to 6 unrevealed ones and corrupts the item (paraphrase) |
| Recombination | removed in 0.5.0 |

Whether several crafting omens stack on one currency use is **Unconfirmed** (0.5.0 only says up to 3 Chaotic waystone omens can be used together).

### 2.7 Desecration (Abyss)

- A bone adds an unrevealed Desecrated modifier; if the item is full, a random modifier is removed to make room. The mod is revealed at the Well of Souls, choosing among 3 options (checked in game by Denilson, 2026-11-30; Omen of Abyssal Echoes rerolls them once, 3 more; the Omen of Light only makes an Orb of Annulment remove Desecrated mods). The options can be regular mods of the item's pool: seen in game (a "Desecrated Prefix Modifier \"Vapourising\" (Tier: 1)", the regular lightning mod, `crates/item_parser/tests/fixtures/rare_crossbow_fractured_corrupted.txt`) and in PoE2DB's community note ("Reveal desecrated modifiers may include base modifiers"); no official patch note says so (**Unconfirmed** officially; the engine models it with `with_regular`). "Items with Desecrated Modifiers cannot be Desecrated again."; limit 1 per item (0.5.0).
- Bones by class (PoE2DB): Jawbone = rare weapon or quiver, Rib = rare armour, Collarbone = rare amulet/ring/belt, Cranium = rare jewel, Vertebrae = waystone ("Preserved Vertebrae no longer drop", 0.4.0). Gnawed: "Maximum Item Level 64"; Preserved: no limit; Ancient: "Minimum Modifier Level 40"; Altered Collarbone: chance for otherworldly modifiers.
- Pools: desecrated mods (level 65 per PoE2DB) grouped by Amanamu, Kurgal and Ulaman; body armour, gloves, boots and helmets have no desecrated prefixes. Weights: unknown (all 1 in the files).

### 2.8 Recombinator

0.5.0: "The Recombinator has been disabled. The Omen of Recombination has been removed. Existing Omens of Recombination will be deleted upon logging in." 0.5.5 does not re-enable it. The engine skips recombination until a patch brings it back. (Our earlier research doc read the `/reclaimexpeditioninventories` line as "still exists"; that line only reclaims items from the deprecated inventory.)

### 2.9 1.0 (2026-12-11): what is public

- Official, 2026-11-11 (https://www.pathofexile.com/forum/view-thread/4013917): Reforging, "A new crafting system that allows players to replace unwanted item modifiers with permanently fractured modifiers", with effects from "blood-infused materials".
- Secondary (Maxroll, updated 2026-11-07, https://maxroll.gg/poe2/news/everything-new-in-path-of-exile-2-1-0), from the reveal livestream: a currency from the league's reward chests marks one or more modifiers as Forgemarked; the Reforging Bench turns each Forgemarked modifier into a new random modifier that is fractured; "Fractured items cannot be Forgemarked further." New Runeforging currencies, e.g. "The Bloodvial of Rithva for example forces your Runeforge to turn into a modifier from the Rithva mod group specifically."
- Patch notes: not published as of 2026-11-30 (several fan sites expect them about a week before launch; **Unconfirmed**). Changes to existing currencies, omens, essences, desecration or weights: **unknown**.

Consequence for the engine: Reforging is a "replace marked mod with a random fractured one from the eligible pool" operation, which the rule format below can express once the notes give the pool and limits.

## 3. Recommendation

### 3.1 Sources, ranked

1. **RePoE PoE 2 export** for mods, bases, tags and item classes: ready JSON with rendered mod text and per-base tier lists, updated within days of each game version, MIT code. Pin the exact commit (`https://raw.githubusercontent.com/repoe-fork/poe2/<sha>/data/mods.json`; 0.5.5.10 is at `4eb0262760c83dde068921479bfa689bb9d576cd`) and check `version.txt`.
2. **Own extraction with `pathofexile-dat` 16.0.1 (MIT) and `dat-schema` (MIT)** from `patch-poe2.poecdn.com`, for `Essences`, `EssenceMods`, `EssenceTargetItemCategories`, `TieredCurrency`, `CurrencyItems`, `Omens` (and `RecombinableClasses` should it return). Also the fallback for everything if RePoE stops updating. Alternative: contribute an `essences.json` exporter to RePoE (it accepts issues and PRs) and drop this step.
3. **Hand-written rules** (`rules.json`) from section 2, each entry with its source URL and patch.
4. PoE2DB and Path of Building: manual cross-checks in review, never copied.

### 3.2 Pipeline (dev-only)

A `xtask` crate (`cargo xtask crafting-data --league <slug> --repoe <sha> --patch <version>`), workspace member with `publish = false`, not a dependency of any shipped crate. It reuses crates already in the workspace (`serde`, `serde_json`, `reqwest`, `tokio`), so it adds no new crate; it still needs the ADR 0004 note in its PR.

1. Download the pinned RePoE files (`mods.json`, `base_items.json`, `mods_by_base.json`, `tags.json`, `item_classes.json`) into a temp dir.
2. Run `npx pathofexile-dat@16.0.1` with a committed `config.json` (patch version + the tables above, English only) — Node is already required for the UI, so no new toolchain. This step downloads only the bundles those tables need; run it once per patch, never on every CI run.
3. Transform: keep `domain` `item` (prefix/suffix/essence-only), `crafted` and `desecrated` equipment mods; drop monster, map, unique and other domains; resolve per-class tier lists; join essences to their mods; attach minimum mod levels to currencies.
4. Write `data/<league>/` (pretty-printed, stable key order, so diffs between patches are reviewable) plus `manifest.json` with sources, RePoE commit, game version, extraction date.
5. A test in `crates/crafting` loads every `data/*/` folder and checks referential integrity (every mod in an essence exists, every group referenced exists, tiers ordered by level).

Patch day: bump the pins, run the xtask, review the diff, update `rules.json` from the patch notes, PR. League folders are kept; the app picks the folder matching the current league (poe2scout already reports it).

Expected size: about 2,600 item prefixes/suffixes plus essences and desecrated mods; a slim schema should stay around 1–2 MB uncompressed.

### 3.3 Data schema (Rust-friendly)

Files in `data/<league>/`:

```
manifest.json    sources, versions, dates, attribution
bases.json       base id -> class, tags, drop level
mods.json        mod id -> definition
pools.json       item class (+ tag set) -> prefix/suffix mod types -> tiers (mod ids by level)
essences.json    essence id -> tier, perfect, mods per item category
currencies.json  currency id -> kind, tier, min mod level, applicable classes
rules.json       hand-written: affix caps, currency/omen operations, limits, with sources
weights.json     optional, our own observed weights; absent = uniform estimate
```

Rust side (sketch for `crates/crafting`, serde-derived, `BTreeMap` for stable order):

```rust
pub struct Manifest {
    pub league: String,          // "Forbidden Rites"
    pub game_version: String,    // "0.5.5.10"
    pub extracted: String,       // ISO date
    pub sources: Vec<Source>,    // name, url, pin (commit/version)
}

pub enum Affix { Prefix, Suffix }
pub enum ModDomain { Item, Crafted, Desecrated, EssenceOnly }

pub struct ModDef {
    pub id: String,              // "IncreasedLife8"
    pub affix: Affix,
    pub domain: ModDomain,
    pub mod_type: String,        // "IncreasedLife": tiers share it
    pub groups: Vec<String>,     // exclusivity
    pub level: u8,               // required item level
    pub tags: Vec<String>,       // implicit/mod tags (omen/catalyst filters)
    pub spawn_tags: Vec<String>, // base tags where weight > 0 (eligibility only)
    pub stats: Vec<StatRange>,   // id, min, max
    pub text: String,            // "+(100-119) to maximum Life"
}

pub struct Pool {                // per item class + base tag set
    pub class: String,
    pub base_tags: Vec<String>,
    pub prefixes: BTreeMap<String, Vec<Tier>>,   // mod_type -> tiers, lowest first
    pub suffixes: BTreeMap<String, Vec<Tier>>,
}
pub struct Tier { pub mod_id: String, pub level: u8 }

pub struct Essence {
    pub id: String, pub tier: u8, pub perfect: bool,
    pub mods: BTreeMap<String, Vec<String>>,     // item category -> mod ids
}

pub struct Currency {
    pub id: String,              // "CurrencyAddModToRare2" (Greater Exalted)
    pub op: String,              // key into rules.json operations
    pub min_mod_level: Option<u8>,
    pub classes: Option<Vec<String>>,            // bones, alloys
}

// rules.json: data, not code (CLAUDE.md: "Crafting rules live in data")
pub struct Rules {
    pub caps: BTreeMap<String, Caps>,            // "magic", "rare", "rare_jewel"
    pub limits: Limits,                          // crafted: 1, desecrated: 1
    pub operations: BTreeMap<String, Operation>,
}
pub enum Operation {             // tagged enum in JSON: {"op": "add_random", ...}
    SetRarity { from: Vec<Rarity>, to: Rarity, then: Vec<Operation> },
    AddRandom { count: u8, side: Option<Affix> },
    RemoveRandom { count: u8, side: Option<Affix>, filter: Option<RemoveFilter> },
    RemoveThenAdd { remove: Box<Operation>, add: Box<Operation> },
    AddGuaranteed { from: String },              // essence/alloy table
    RerollValues, Fracture { min_mods: u8 }, Corrupt, Foresee,
}
pub struct Omen { pub id: String, pub applies_to: String, pub modifies: OmenEffect }
```

Each `rules.json` entry carries `"source": "<url>"` and `"since": "<patch>"`, so a rule can be traced to its patch note. `weights.json` entries carry `"source": "observed"` and a sample size; the UI shows "estimate" whenever a weight is uniform.

## Follow-ups

- Read the 1.0 patch notes when they come out (expected early December 2026); update section 2 and write the 1.0 `rules.json` entries (Reforging, Runeforging bloodvials).
- After 1.0 launches: run the pipeline against the 1.0 export, check that weights are still all 1 and whether the Recombinator returns.
- Confirm in game: desecration reveal option count, Vaal outcome list, whether crafting omens stack, Chaos re-adding the removed group, jewel affix caps.
- Correct [policies-and-data-sources.md](policies-and-data-sources.md#5-crafting-mechanics-current-patch-for-phase-4): the Recombinator is disabled since 0.5.0 (done in this PR).
- `data/` folders are keyed by league, with the game version in `manifest.json` (decided 2026-11-30).
