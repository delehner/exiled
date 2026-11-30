# Path of Building (PoE 2) export format

Research for Phase 2 of [`plan.md`](../plan.md) (import a build from Path of Building). Implemented by [`crates/build`](../../crates/build).

All source links point to [PathOfBuildingCommunity/PathOfBuilding-PoE2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) at commit [`601768bd`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/tree/601768bd105869618c3d6581b883e5d7aeec91b2) (2026-11-10). Abbreviation below: `PoB@601768bd/<path>#L<n>` means `https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/<path>#L<n>`.

## License

Path of Building Community is MIT-licensed ([`LICENSE.md`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/LICENSE.md), "Copyright (c) 2016 David Gowor"). We only read the build format users export; no PoB code, game data tables or fixtures are copied into exiled. The format study is credited in `NOTICE`.

## Build code

The "Import/Export Build" tab generates the code as:

```lua
common.base64.encode(Deflate(self.build:SaveDB("code"))):gsub("+","-"):gsub("/","_")
```

([`src/Classes/ImportTab.lua#L136`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/ImportTab.lua#L136))

and imports with the reverse ([`ImportTab.lua#L263`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/ImportTab.lua#L263), [`src/Modules/Common.lua#L1052-L1076`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/Common.lua#L1052-L1076)):

```lua
Inflate(common.base64.decode(buf:gsub("-","+"):gsub("_","/")))
```

So a code is:

1. The build XML (below), as UTF-8.
2. Compressed by `Deflate`, which writes a **zlib** stream by default (gzip only when asked). `Inflate` auto-detects zlib or gzip headers and rejects raw DEFLATE ([`src/_SimpleGraphic.def.lua#L397-L411`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/_SimpleGraphic.def.lua#L397-L411); the implementation is native, in SimpleGraphic, linked against zlib).
3. Base64 with the URL-safe alphabet (`+` → `-`, `/` → `_`). Padding `=` is kept by PoB's encoder.

`crates/build` accepts: surrounding/embedded whitespace, padding or none, either alphabet, zlib or gzip.

PoB also accepts build-site URLs (Maxroll, pobb.in, poe.ninja, poe2db.tw, Pastebin, Rentry) and downloads the code from them ([`src/Modules/BuildSiteTools.lua`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/BuildSiteTools.lua)). exiled does not fetch URLs yet (see open questions).

## XML schema

The document is composed by `buildMode:SaveDB` ([`src/Modules/Build.lua#L2746-L2770`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/Build.lua#L2746-L2770)): root `<PathOfBuilding2>` (the PoE 1 PoB uses `<PathOfBuilding>`, which the loader rejects, [`Build.lua#L2700`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/Build.lua#L2700)), then `<Build>` first and one element per saver, sorted by name ([`Build.lua#L544-L554`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/Build.lua#L544-L554)): `Calcs`, `Config`, `Import`, `Items`, `Notes`, `Party`, `Skills`, `Tree`, `TreeView`.

Lua's `tostring(nil)` leaks into attributes as the string `"nil"` (e.g. `secondaryAscendClassId="nil"`, `corruptLevel="nil"`); we treat it as absent.

### `<Build>`

[`Build.lua#L1180-L1189`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/Build.lua#L1180-L1189): `targetVersion` (game version family, `"0_1"` today), `viewMode`, `level`, `className`, `ascendClassName` (`"None"` without ascendancy), `mainSocketGroup`, `characterLevelAutoMode`. Children: `<Spectre id>`, `<BeastCompanion id>`, `<PlayerStat stat value>`, `<MinionStat>`, `<FullDPSSkill>` (PoB's computed stats; we ignore them, see plan section 8).

### `<Tree activeSpec>` / `<Spec>`

[`src/Classes/TreeTab.lua#L528-L539`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/TreeTab.lua#L528-L539), [`src/Classes/PassiveSpec.lua#L252-L340`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/PassiveSpec.lua#L252-L340).

- `activeSpec` is a **1-based index** into the `<Spec>` list.
- `<Spec>` attributes: `title`, `treeVersion` (passive tree data version, `0_1` … `0_5` in `src/TreeData/`), `classId`, `ascendClassId` (PoB indexes, marked "TODO remove old class format"), `classInternalId`, `ascendancyInternalId` (new format), `secondaryAscendClassId`, `nodes` (comma-separated, sorted allocated node ids; granted free nodes left out), `masteryEffects` (`{node,effect}` pairs, PoE 1 heritage).
- Children: `<URL>` (legacy official tree URL), `<WeaponSet1 nodes>` / `<WeaponSet2 nodes>` (nodes tied to a weapon set), `<Sockets><Socket nodeId itemId>` (jewels; `itemId` refers to `<Items><Item id>`), `<Overrides><AttributeOverride strNodes dexNodes intNodes>` (attribute choice on attribute nodes), `<Notes>` (per-node author notes).

Several specs per build are how guides express levelling stages ("Act 1", "Act 3", "Endgame").

### `<Skills activeSkillSet>` / `<SkillSet>` / `<Skill>` / `<Gem>`

[`src/Classes/SkillsTab.lua#L451-L530`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/SkillsTab.lua#L451-L530); load-side defaults at [`#L294`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/SkillsTab.lua#L294) and [`#L341-L345`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/SkillsTab.lua#L341-L345).

- `activeSkillSet` is a skill set **id**, not an index. Old files have `<Skill>` directly under `<Skills>` (no sets).
- `<SkillSet id title>`.
- `<Skill>` is a socket group: `enabled` (older files: `active`), `label`, `slot` and `source` (groups granted by an item), `mainActiveSkill` (1-based), `includeInFullDPS`, `groupCount`, `set1`/`set2`, and `removed*` for removed item-granted groups.
- `<Gem>`: `nameSpec` (display name), `skillId` (granted effect id, e.g. `FireballPlayer`, `SupportFocusedCursePlayer`), `gemId` (game metadata id, e.g. `Metadata/Items/Gem/SkillGemFireball`, `Metadata/Items/Gem/SupportGemFocusedCurse`), `variantId`, `level`, `quality`, `enabled` (missing = enabled), `count`, `corrupted`, plus calc-only state (`statSetIndex`, `skillPart`, `skillMinion`...).
- **No support flag is saved.** PoB derives it from its gem data (`gemType = "Support"`, e.g. [`src/Data/Gems.lua#L7592-L7601`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Data/Gems.lua#L7592-L7601)). We infer it from the ids: `gemId` last segment starting with `SupportGem`, or `skillId` starting with `Support`.

### `<Items activeItemSet>` / `<Item>` / `<ItemSet>` / `<Slot>`

[`src/Classes/ItemsTab.lua#L1349-L1419`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/ItemsTab.lua#L1349-L1419); load at [`#L1220-L1268`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/ItemsTab.lua#L1220-L1268).

- `<Item id variant variantAlt...>`: element text is the item in **PoB's own text format**, followed by legacy `<ModRange id range>` children.
- `<ItemSet id title useSecondWeaponSet>` with `<Slot name itemId itemPbURL active note>` (`itemId="0"` = empty), `<SocketIdURL>` for tree jewel sockets (the jewel itself is in `<Spec><Sockets>`), and `<RuneSlot slotName runeName>`. `activeItemSet` is an id.
- Slot names: `Weapon 1`, `Weapon 2`, `Weapon 1 Swap`, `Helmet`, `Body Armour`, `Gloves`, `Boots`, `Amulet`, `Ring 1`, `Ring 2`, `Belt`, `Flask 1`, `Charm 1`...

#### PoB item text vs. game clipboard text

Written by `ItemClass:BuildRaw` ([`src/Classes/Item.lua#L1857-L2131`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/Item.lua#L1857-L2131)). It is **not** the Ctrl+C layout `item_parser` reads:

- One block, no `--------` separators, no `Item Class:` line.
- `Rarity: NORMAL|MAGIC|RARE|UNIQUE|RELIC` (upper case).
- Name and base lines, then `Key: value` lines: defences, `Unique ID`, `Item Level`, `Quality: 20` (no `%`), `Sockets: S S` plus `Rune: <name>` per socket, `LevelReq: 60`, `Variant:` / `Selected Variant:` for uniques, `Prefix:`/`Suffix:` mod ids for crafted items, and more.
- `Implicits: N`: the next N lines are rune, enchant and implicit mods (in that order); the rest are explicit mods.
- Mod lines carry `{tag}` prefixes: `{crafted}`, `{fractured}`, `{desecrated}`, `{rune}`, `{enchant}`, `{mutated}`, `{custom}`, `{disabled}`, `{range:0.5}`, `{tags:...}`, `{variant:1,2}`, `{version:...}`, `{group:...}`, `{base:...}`.
- Unique mods keep their roll range in the text (`+(60-80) to maximum Life`) with the roll as `{range:r}`.
- Trailing flags: `Mirrored`, `Sanctified`, `Corrupted`, `Twice Corrupted`.

`crates/build` converts this to the game layout (sections, `(implicit)`/`(rune)`/`(enchant)`/`(crafted)`/`(fractured)`/`(desecrated)` markers, `Requires: Level N`, `Quality: +N%`, variant filtering) and runs `item_parser`.

Variant filtering follows `ItemClass:CheckModLineVariant` ([`Item.lua#L2323-L2358`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/Item.lua#L2323-L2358)): a `{variant:…}` line is kept when it lists `Selected Variant` or any `Selected Alt Variant` … `Selected Alt Variant Five` (falling back to the `variant`/`variantAlt…` XML attributes); `{version:…}` lines need `Selected Version`, `{base:…}` lines need `Selected Base Variant`, and `{group:…}` lines need a matching `Selected Variant Group: g=v`. With no selection recorded, every line is kept. Items from PoB's unique database have no item level; the converter adds a placeholder so the explicit section parses, and the crate clears `item_level` afterwards. When conversion or parsing fails, `parsed` is `None` and `raw` is kept.

### `<Config activeConfigSet>` / `<ConfigSet>` / `<Input>`

[`src/Classes/ConfigTab.lua#L1000-L1030`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Classes/ConfigTab.lua#L1000-L1030): `<ConfigSet id title>` with `<Input name number|boolean|string>` (only values that differ from the default) and `<Placeholder name number|string>` (UI placeholders, not user input).

### Other sections

`<Notes>` (free text), `<Import>` (last import link / account), `<Party>`, `<Calcs>`, `<TreeView>`: UI and calculation state, not needed for a build guide.

## Safety

- Inflated XML is capped at 8 MiB and the code at 2 MiB (a zlib stream of spaces expands ~1000×).
- `roxmltree` with DTDs disabled (no entity expansion) and a node limit.
- The parser is lenient with unknown elements/attributes (PoB adds fields often) and strict with malformed numbers in fields we use (`InvalidAttribute` error).

## Fixtures

- `crates/build/tests/fixtures/real_0_5_0.code`: **real** code exported from PoB-PoE2 by the maintainer for game version 0.5.0 (league "Runes of Aldur"): level 97 Mercenary / Witchhunter, one tree spec (130 nodes, tree version `0_5`), 15 skill groups with 55 gems, 25 items, all of which convert and parse. Identifiers were neutralised before committing: `<Import lastCharacterHash>` and the 23 item `Unique ID:` values are zeros, and the XML was re-encoded with the same scheme. No account or character name, notes or other personal data were present.
- `crates/build/tests/fixtures/synthetic_witch.xml`: **synthetic**, hand-written from the save code above, for the cases the real build lacks (several specs and skill sets, variants, weapon sets, a non-PoB item, legacy `<ModRange>`).

The PoB-PoE2 repository itself has no exported codes: its specs (`spec/System/*_spec.lua`) build state in Lua.

Observations from the real export:

- `targetVersion="0_1"` on a 0.5 build: it is PoB's game family, not the patch; the patch is the spec's `treeVersion`.
- Rune and idol lines are written `{enchant}{rune}...` and counted in `Implicits: N`. PoB also lists the conditional `Bonded: ...` rune effects, which the game's Ctrl+C text of the same item does not show.
- Gem `gemId` uses both `Metadata/Items/Gem/...` and `Metadata/Items/Gems/...`.
- A config pseudo-skill (`skillId="EnemyExplode"`, label "On Kill Monster Explosion") is saved as a `<Gem>` with an empty `nameSpec`; we use the skill id as its name.
- `LevelReq: 0` is written for items without a requirement; the converter drops it.

## Open questions

1. **More real fixtures.** One real endgame build is covered. A levelling guide with several specs and skill sets, and a build with versioned or variant uniques, would cover what is still synthetic.
2. **Build-site URLs.** Fetching from pobb.in / poe.ninja / Maxroll is a network call per user action; decide whether it belongs in exiled and under which terms of each site.
3. **Node ids → meaning.** The tree only gives node ids. Showing "next passive to take" needs the passive tree data (GGG publishes it for PoE 1; for PoE 2 PoB ships `src/TreeData/<version>/tree.lua`, extracted from the game). Source and license of tree data for exiled is undecided.
4. **Unique roll ranges.** `+(60-80) to maximum Life` is kept as text. Resolving `{range:r}` to a value needs PoB's per-stat rounding; for build costing the range itself is probably more useful. Decide when Phase 2 costing starts.
5. **Class requirement mod lines** are written between enchants and implicits without being counted in `Implicits: N`; rare, not handled.
6. **In-game BuildPlanner.** PoB-PoE2 can also export a `.build` JSON file for the game's own BuildPlanner ([`src/Modules/BuildExportPoE2.lua`](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/blob/601768bd105869618c3d6581b883e5d7aeec91b2/src/Modules/BuildExportPoE2.lua), the module points to GGG's docs at <https://www.pathofexile.com/developer/docs/game>). An official format could be a second import source worth evaluating.
7. **Independent variants in versioned items.** In PoB, when an item has versions or variant groups, a plain `{variant:…}` line (no group) is dropped unless the item "has independent variants" (`HasIndependentVariants`); we keep it when the variant matches. Revisit with a real versioned unique.
8. **`classId` vs `classInternalId`.** PoB marks `classId`/`ascendClassId` for removal; when it happens we should read `classInternalId`/`ascendancyInternalId`. The `<Build className ascendClassName>` names are stable today.
