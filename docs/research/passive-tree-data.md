# Passive tree, gem and zone data for the build guide (research, 2026-11-30)

Issue #64. Where the build guide gets the PoE 2 passive tree (node ids equal to PoB's, names, kinds, connections, ascendancy nodes), gem level requirements and the zones of each act, and what we may redistribute. Policies change: re-check before each release and after 1.0 (Dec 11, 2026).

## 1. Passive tree

### Grinding Gear Games' official export (chosen)

- Repository: https://github.com/grindinggear/poe2-skilltree-export (GGG's GitHub organisation; created 2026-05-25, last push 2026-09-04). README, verbatim: "Exported data for Path of Exile 2's Passive Skill Tree. Please see the [OAuth Documentation](https://www.pathofexile.com/developer/docs) for more information."
- Versions are commits named after the game patch: `0.4.0`, `0.5.0 Preview`, `0.5.0 Preview 2`, `0.5.1`, `0.5.2`, `0.5.4`, `0.5.5` (tags `0.4.0` … `0.5.2`). Pinned: commit `bd87e6512c92b868542eddfb1ba4ea8b6dc2da36` ("0.5.5", 2026-09-04), `data.json` 5,140,821 bytes, SHA-256 `b52be9c4f17e4114064255ef1b8c58292e9db0e395d95af235a8d3fef0d44642`.
- Content (`data.json`): `tree`, `classes` (12, with ascendancies), `groups`, `nodes` (5,153 including the hidden `root`), `edges`, `skillOverrides`, `jewelSlots`, bounds. Each node has `skill` (the id), `name`, flags (`isNotable`, `isKeystone`, `isJewelSocket`, `isMastery`, `isGenericAttribute`, `isAscendancyStart`), `ascendancyId`, `classStartIndex`, `stats`, `out`/`in` (connections) and art/position fields.
- **Same ids as PoB:** all 130 node ids of our real fixture (`crates/build/tests/fixtures/real_0_5_0.code`, Mercenary/Witchhunter, game 0.5) exist in the 0.5.5 export; PoB's `classId` matches the index used by `classStartIndex` (Mercenary = 9, starting at the shared Duelist node).
- **License:** the repository has no license file (GitHub reports none), so by default GGG keeps all rights. GGG publishes it, in its own organisation, for third-party tools, and points to its developer docs, whose policy section is the one quoted in [`policies-and-data-sources.md`](policies-and-data-sources.md) section 1 (the developer docs page is behind a Cloudflare challenge from this environment today; it was read on 2026-11-29). The PoE 1 counterpart (`grindinggear/skilltree-export`) has been used the same way by community tools (planners, build sites) for years. **Unconfirmed:** an explicit grant to redistribute derived JSON. Mitigation below.
- **1.0:** GGG has updated the export for every patch since 0.4.0, a few days after release; expect a `1.0.0` commit around Dec 11, 2026. Updating is one manifest regeneration (`data/passive-tree/README.md`).

### Other sources (not used)

| Source | Why not |
|---|---|
| Path of Building (PoE 2 fork) `src/Data/TreeData` | MIT, but CLAUDE.md forbids copying PoB code or data; its tree JSON is itself derived from GGG's export |
| Game file extraction (RePoE fork, `PassiveSkills` table) | Works (the crafting data uses RePoE, #71), but the official export already has names and connections in one file; the game tables need joins and art-free reconstruction of connections |
| poe2db.tw | No license or terms for reuse; scraping a site |
| poe2wiki.net | CC BY-NC-SA 3.0 (non-commercial, share-alike): incompatible with an app that may be sold and with our license; and the tree is not there as data |

### Decision and how it is distributed

Denilson's direction (2026-11-30): no large GGG-derived dataset in the repository (it will be public); keep a generator; distribute versioned data from our own site with hash verification; bundle only small fixtures.

- **Generator:** `cargo run -p guide --bin gen-passive-tree` (`crates/guide/src/bin/gen-passive-tree.rs`, logic in `crates/guide/src/tree.rs`): GGG's `data.json` → `passive-tree-<game version>-<hash prefix>.json`, ~600 KB, keeping only each node's name, kind, ascendancy, class start, connections and, since schema 2, GGG's string id of the node (for the in-game Build Planner's `.build` files) and a few tags derived from its stat text (`life`, `defence`, `damage` and damage kinds, for ordering the passives; the stat text itself is not kept), with no flavour text, art or positions. Deterministic output.
- **In git:** only `data/passive-tree/manifest.json` (pinned repository, commit, SHA-256 of GGG's file, name, size and SHA-256 of the generated file). The tests use a hand-written synthetic tree (`crates/guide/tests/fixtures/synthetic_tree.json`).
- **Publishing:** the release workflow (`tree-data` job) downloads the pinned export, regenerates the file with `--check` (fails if either hash differs from the manifest) and the `publish` job uploads it to `https://exiled.denilsonlehner.com/updates/data/passive-tree/<file>` (immutable, content-addressed; inside `updates/`, which the release role may already write).
- **In the app:** downloaded the first time the guide opens, verified against the manifest compiled into the binary, cached in the app cache dir. Without it the guide lists each stage's passives unordered (the spec's "no tree data" mode).
- **Attribution:** `data/NOTICE`. **Takedown:** if GGG asks, we stop publishing the file (the guide keeps working without it).

## 2. Gem level requirements

- **No official export.** GGG publishes no gem data on GitHub (the organisation has `poe2-skilltree-export`, `skilltree-export`, `atlastree-export` and unrelated libraries; checked 2026-11-30).
- PoE 2 gems are cut from uncut gems of a tier; the character level a gem needs depends on its level (`GrantedEffectsPerLevel` in the game files, reachable through RePoE). That is game data again, and it would only refine when a support can be socketed.
- **Decision:** no gem data for now. Gem steps come from PoB's skill sets (the player's own stages): the first set adds its gems at level 1 (or the set title's level), later sets add, remove or swap per skill group at their title's level. Revisit with RePoE through the same generator-and-CDN path if players ask for it.

## 3. Zones per act

- No official export of world areas. The game log gives the zone name and the area level (`log_watcher`); RePoE's `world_areas` has act numbers per area (game data).
- **Decision:** `GuideStep::act` comes from stage titles ("Act 2"); the position follows the level, and the zone is reported. A zone → act table can follow from RePoE through the generator and CDN path, if the level proves too coarse.

## 4. Policy check (GGG)

The guide reads only the PoB build the player pasted, our CDN file and, with **Read game log** on, the level and zone `Client.txt` already shows. It sends nothing to the game, reads no clipboard, searches no trade, and nothing from the log leaves the machine (the agent's progress sharing is separate and opt-in, ADR 0009).
