# Launch day playbook (Path of Exile 2 1.0)

Path of Exile 2 1.0 launches on **2026-12-11**. Item text, leagues and the trade site can change that day. This is what to do in the first hours so exiled keeps pricing, and how to ship a fix (or step back) fast. Releases follow [`release.md`](release.md); this file only adds the launch-day order.

## Before the launch

- [ ] The latest release (v0.3.0 or later) is out, and `https://exiledoverlay.com/updates/latest.json` shows it.
- [ ] Its **App: Release** run is less than 30 days old: the **publish** rollback below re-uses that run's artifact, which expires after 30 days.
- [ ] The patch flow ran end to end at least once (rehearsal): fix PR, release PR, merge, tag, **App: Release**, `latest.json` checked. v0.3.0 itself counts.
- [ ] A Windows machine with the game client **in English** and a clean exiled install, to capture items and check the overlay.

## How exiled follows a new league

- **Live 1.0 leagues (checked 2026-12-11):** the trade site lists `Conquerors of Wraeclast`, `HC Conquerors of Wraeclast`, `Standard` and `Hardcore` (no Early Access league). poe2scout names them the same (`Value`; `ShortName` `conquerors`/`conquerorshc`, accepted in its paths too) and marks both current; the Early Access leagues are listed there as past. poe.ninja names its economy leagues by the same id (`name`, used in `league=`); not re-checked on launch day (unreachable from the dev machine).
- **League field empty (default):** prices come from poe2scout's current league. With two softcore leagues running, the trade site's newest wins even if poe2scout still marks an older one (with trade off: poe2scout's current one); until poe2scout has data for it, currency and unique checks say "no prices for this league yet", never the old league's. With only Standard and Hardcore listed (the trade site before the league opens), Standard; a hardcore league only when nothing else is listed, and Settings says so. A league typed in **Settings → League** always wins. exiled checks poe2scout's league list at most every 10 minutes (on a price check) and switches as soon as poe2scout marks the new league current. No restart, no release.
- **Before poe2scout lists the new league:** type its name in **Settings → League**, as the trade site shows it. Trade searches (rares) use it right away. Currency and unique prices say "poe2scout has no prices for the league … yet" until poe2scout has them; then they come back by themselves. Clear the field once poe2scout marks the league current.
- **Trade league name:** exiled uses poe2scout's league name for the trade search. If a rare check says "the trade site does not know the league …", compare with the league names the trade site lists (its league dropdown, or `https://www.pathofexile.com/api/trade2/data/leagues` opened once in a browser) and type the trade site's name in **Settings → League**. If the two sites name the league differently, that is a patch (see below).

## First hour: captures

Hover each item and press the Select item hotkey (**F2** by default; with **Copy the item for me** off, press **Ctrl+C** first); note what the overlay shows (parsed fields, price, message). The item text stays on the clipboard after the check: save the text of every item, whether or not exiled got it right, into a file per item. Use the English client first; then, if possible, capture a rare (Ctrl+C and Ctrl+Alt+C), a currency stack and a unique in each other client language (pt-BR, es, ru, ja, ko): they replace the synthetic fixtures in `crates/item_parser/tests/fixtures/localized/` and give the header words and markers for `xtask/rules/item-text/<code>.json`. Run **App: Data** once the trade sites show 1.0's stats.

| # | Item | What to check |
| --- | --- | --- |
| 1 | Currency (e.g. Exalted Orb, Divine Orb, a stack) | Name, stack size, poe2scout price |
| 2 | Unique (any slot) | Name and base, poe2scout price or "no price yet" |
| 3 | Rare weapon | Damage lines, mods (prefix/suffix, tiers with Ctrl+Alt+C), trade search |
| 4 | Rare armour piece | Armour/evasion/energy shield, mods, trade search |
| 5 | Rare jewel | Mods, trade search |
| 6 | Map / waystone and a tablet | Tier, mods, item class |
| 7 | Skill gem (and a support gem) | Level, quality, poe2scout price |
| 8 | Item with a granted skill | The granted skill line |
| 9 | Corrupted item | Corrupted flag, implicit/enchant lines |
| 10 | Anything new in 1.0 (new currency, new item class, Reforging results) | Parsed at all? |
| 11 | A vendor item (any NPC) | The **For your build** line; then paste each **Vendor** search (Upgrades view, both presets) in the vendor's search box and check the highlights and that the 250-character limit still holds ([vendor search](research/vendor-search.md)); then turn on **Vendor search hotkey** and press F6 with the vendor open: the box opens, its old text is replaced, the items highlight without Enter, and the clipboard comes back |

Also from the game folder, `logs\Client.txt`: copy one real line of each kind and check that the overlay's level and zone line follows (setting **Read game log** on):

- a level up (`… : <name> (<class>) is now level N`),
- a zone change (`[SCENE] Set Source [<zone>]` or `You have entered <zone>.`),
- an area generation (`Generating level N area "<id>" with seed …`).

Replace the character name with a made-up one before the line goes anywhere.

Then check `%LOCALAPPDATA%\com.delehner.exiled\logs\exiled.log` (tray → **Open log folder**) for warnings: failed price lookups, a crash line (`ERROR panic: crash in exiled X.Y.Z on Windows …`).

## PoE 2 1.0 compatibility: verify in the live game (change `poe2-1-0-compat`)

Shipped from the patch notes ([official](https://pathofexile2.com/community/post/683), via [poe-vault's quotes](https://www.poe-vault.com/poe2/news/path-of-exile-2-1-0-patch-notes-the-biggest-changes)) before the launch; each item below is a guess to confirm or fix with a real capture.

- [ ] **Shield `Item Class:` text:** copy a tower shield, a crest shield and a targe; the class lines must read exactly `Tower Shields`, `Crest Shields` and `Targes`. The fixtures `crates/item_parser/tests/fixtures/rare_tower_shield_1_0.txt`, `rare_crest_shield_1_0.txt` and `rare_targe_1_0.txt` are **synthetic**: replace them with the real captures. Also check that the trade search still uses the `armour.shield` category for all three. Client data (1.0.0.2.3 `ItemClasses`, 2026-12-11) already names them `Tower Shields`, `Crest Shields` and `Targes` and has **no `Shields` class any more**: the generated filter writes only 1.0 classes (`crates/filter/src/classes.rs`); check that the game loads it.
- [ ] **Waystone monster level:** copy a waystone and note the line with the monster/area level (wording and position).
- [ ] **Reforging currency:** the exact name of the reforging currency (the stack's first name line) and whether poe2scout prices it. The trade site's `/api/trade2/data/static` (2026-12-11) lists no currency named "reforg…"; it has a new "Forgemarks & Bloodmarks" group (Crimson Iron, Bloodvial of …) and "Verisium" (alloys, Starlit Ore): check in game which one reforges.
- [x] **Shield trade category:** `/api/trade2/data/items` has Tower Shield, Crest Shield and Targe bases; `/data/filters` has no category per shield class, only `armour.shield` (plus `armour.buckler`, `armour.focus`), so all three stay on `armour.shield`.
- [x] **Trade league ids:** `Conquerors of Wraeclast`, `HC Conquerors of Wraeclast`, `Standard`, `Hardcore`; the Early Access league is not listed (fixture `crates/pricing/tests/fixtures/trade_leagues.json` is that answer). With the League field empty, check that F2 uses the trade site's newest league (never "the current league is unknown", never the Early Access league's prices).
- [ ] **Log lines:** in `Client.txt`, one real level-up (`: <name> (<class>) is now level N`), zone (`You have entered <zone>.` and `[SCENE] Set Source [<zone>]`), join (`: <name> has joined the area.`) and death (`: <name> has been slain.`) line each; check the overlay's level and zone follow, and the character detection (identity) still asks before taking a party member.
- [ ] **Act 5 and 6 zone names:** the names the log writes for the Act 5 and 6 zones (the interludes are gone): Acts 5 and 6 are now in `crates/guide/data/campaign.json` from the poe2db.tw area pages (all `verify: true`): check the names the log writes, the route, waypoints and bosses in game and drop the flag (or fix the line); a zone still missing shows "not in the guide yet"; regenerate `crates/telemetry/src/acts.rs` from the 1.0 RePoE export (`G[1-6]`).
- [ ] **Classes missing from `base_class`:** a class the app does not know (`crates/log_watcher/src/identity.rs`, `base_class`) never proves a saved character, so the overlay asks "Is X you?" again at every login until it is added there; add any class or ascendancy the log writes that is not in that table.
- [ ] **"Master at Arms" spelling:** how the log writes the Duelist ascendancy (`Master at Arms` or `Master-at-Arms`; both are accepted) and the other new class names (Duelist, Knight, Shadow, Assassin, Infiltrator, Spirit Walker, Martial Artist).
- [ ] **Charm slots 4 to 6:** a belt or item that gives charm slots 4, 5 and 6: the `has # charm slots` line parses and matches a trade stat; the inventory icons line up on the new charm slots.
- [ ] **Passive tree export:** `data/passive-tree/manifest.json` pins GGG's `poe2-skilltree-export` commit `73854d1` ("1.0.0 preview", 2026-12-11); run **App: Data** from `main` to publish it, re-pin if GGG pushes a final 1.0.0 commit, and check the passive tree and the log's passive ids. The ignored test `real_build_with_real_tree` uses a 0.5.0 build: it needs a 1.0 build fixture.
- [ ] **Maps that can fail:** Jade Isles, Derelict Mansion, Patriarch Halls, Matriarch Halls, Sacred Reservoir and Sealed Vault show "One attempt only: dying ends the map"; confirm in game and drop `verify: true` (`crates/guide/data/maps.json`).

## Captures into fixtures

Every parser change adds or updates a fixture ([`CLAUDE.md`](../CLAUDE.md)); real captures beat hand-written ones.

1. Item text → `crates/item_parser/tests/fixtures/<rarity>_<what>.txt`, named like the existing ones (e.g. `rare_bow_1_0.txt`). Keep the text exactly as copied (no trimming); remove a price note (`Note: ~price …`) if there is one.
2. Add a test in `crates/item_parser/tests/fixtures.rs` asserting what the overlay must show (class, rarity, name, base, item level, mods). A capture that already parses well still gets a short test: it pins 1.0's format.
3. Price-related changes (a new currency category, a renamed league field) get a JSON fixture in `crates/pricing/tests/fixtures/` from the live answer, and an offline test.
4. `Client.txt` lines → `crates/log_watcher/tests/fixtures/` with made-up character names (the file header says so), CRLF kept.

## Mini HUD: in-game checks (Denilson)

- [ ] **Badge and toasts:** F2 over an item shows the pill next to the mouse (over the inventory: just below the grid, covering no cell; the window no bigger than the pill) and the game keeps the focus (keep moving with the keyboard); a click on the badge opens the overlay on the item; F6 shows "Busca aplicada" and clicks pass through the toast.
- [ ] **Inventory grid:** at 1920×1080, F2 over the top-left and the bottom-right inventory cells, then press I: the icons sit on those two cells. If not, measure the grid (left, top, cell size at 1080p) and fix `RIGHT_TO_GRID`, `BOTTOM_TO_GRID` and `CELL` in `crates/domain/src/inventory.rs`; check 2560×1440, an ultrawide and 4:3 if at hand. **Calibrate** in Settings must line them up in any case.
- [ ] **Closing the inventory hides the icons** (change `inventory-close-x`): open it with I, then close it with the panel's X, with Space, by clicking the game world and by changing zone: the icons go each time, and clicking items in the panel never hides them. If the X does not hide them at 1080p and 1440p, measure the button and fix `CLOSE_BUTTON` / `HEADER_TOP` in `crates/domain/src/inventory.rs`.
- [ ] **The inventory key still opens the inventory** with the hook on, Escape still closes the game's panels, and Enter still opens the chat; a "b" typed in the chat does not show or hide the icons.
- [ ] **Equipment slots line up**: Select item on each equipped item (weapons, helmet, body, amulet, rings, gloves, belt, boots, flasks) puts its icon on that slot at 1080p and 1440p (`domain::inventory::SLOTS`, measured on one 1440p capture).
- [ ] **Clicking an inventory icon** opens its result in the overlay and the game keeps the focus; a click next to the icon picks the item up in the game.

## Active guide: in-game checks (Denilson)

- [ ] **Lines:** with **Read game log** on, entering Clearfell shows "Clearfell: Defeat Beira of the Rotten Pack · WP · → The Grelwood" centered below the zone name (20% down), whole (not cut), without flicker, and the game keeps the focus; the app log has one "active guide: prompt N shown" line per prompt and no "window moves in one second" warning; the pill stays until ✓ or ✕ (or until you enter The Grelwood, which replaces it); ✓ checks the zone on the Guide tab; F2 over it shows the badge, then the prompt comes back; a level-up shows the passive point and closes once the point is spent. If nothing shows, check the 1.0 wording of `: You have entered <area>.` and the level-up line in `Client.txt` (`crates/log_watcher/src/parse.rs`).
- [ ] **Names:** 1.0 may rename or add zones and maps: compare the areas the log writes with `crates/guide/data/campaign.json` and `maps.json` (unknown names just show nothing) and add the new ones.
- [ ] **Place and click:** the pill does not cover the game's own top UI; clicking the pill's text opens the Guide tab; every prompt has the same two-line layout; clicks pass through pills without it.
- [ ] **Zone guide window (change `guide-window`):** ✕ on the pill, then F7: the same zone's guide comes back (F7 again hides it); the tray's **Zone guide** does the same. **Move** (✥) shows a dashed edge: drag the pill, release, change zone: it shows where you left it; the game keeps the focus all along (WASD still moves the character right after). Layout button: the tall panel with every highlight; with Move on, drag its bottom grip; restart exiled: layout, place and height are kept; change the game's resolution or window it: still inside the game. A click on a row checks it off; restart: still checked for that character.

## Active guide: to-do lines to verify (change `guide-window`)

The zone guide checks a to-do off by itself only when the game log shows it really done inside the zone (`done_when` in `crates/guide/data/campaign.json`): a boss's defeat or death line (`npc` + `says`), a quest-reward or item-received system line (`system`), or a level. A boss's opening line never counts, and a pattern for a boss needs `says`. Shipped (from a real 1.0 `Client.txt`, test29): three confirmed death lines (`cemetery-of-the-eternals:boss` "Together... at last", `singing-caverns:boss` "We could have been... so much more", `halls-of-the-dead:boss` "Yama sees you. You are worthy"), three seen once and still `verify` (`buried-shrines:boss`, `journey-s-end:boss`, `halani-gates:boss`), and the three act-end bosses checked off when the next act is entered live (`ogham-manor:boss`, `black-chambers:boss`, `square-of-the-saviour:boss` (act 5 data, `verify`); `entered`). Check in the game: a party member's portal into the next act must not let a character skip the act's last boss (else the entry would check it off wrongly), and whether the log writes `...` or `…` in the death lines (`says` needs the same character). Most 1.0 bosses write nothing to the log (40 of 63, The Rotten Druid among them) or only battle cries: those stay for the player's click unless their kill is the only way on. In the game with **Read game log** on, for each boss below: confirm `Client.txt` writes its lines as `<Boss name>: <text>` (no channel prefix) with exactly that name, note the line it says when it dies, and add `"done_when": [{"npc": "<Boss name>", "says": "<part of the death line>"}]` to the highlight. Bosses with a one-word name can't be matched (the log reader takes speakers with a space or comma only). Also capture any `: <text>` system line written when a quest reward or item is received, and add it as a `system` pattern on the matching `reward` or `quest` highlight. A click on a to-do (pill, panel or Guide tab) always works meanwhile.

| Highlight | Zone | Boss (capture its death line) |
| --- | --- | --- |
| `riverbank:boss` | The Riverbank | `The Bloated Miller` |
| `mud-burrow:boss` | Mud Burrow | `The Devourer` |
| `grelwood:boss` | The Grelwood | `The Brambleghast` |
| `red-vale:boss` | The Red Vale | `The Rust King` |
| `grim-tangle:boss` | The Grim Tangle | `The Rotten Druid` |
| `cemetery-of-the-eternals:boss` | Cemetery of the Eternals | `Lachlann of Endless Lament` |
| `tomb-of-the-consort:boss` | Tomb of the Consort | `Asinia, the Praetor's Consort` |
| `mausoleum-of-the-praetor:boss` | Mausoleum of the Praetor | `Draven, the Eternal Praetor` |
| `ogham-village:boss` | Ogham Village | `The Executioner` |
| `ogham-manor:boss` | Ogham Manor | `Count Geonor` |
| `mawdun-mine:boss` | Mawdun Mine | `Rudja, the Dread Engineer` |
| `traitor-s-passage:boss` | Traitor's Passage | `Balbala, the Traitor` |
| `halani-gates:boss` | The Halani Gates | `Jamanra, the Risen King` |
| `buried-shrines:boss` | Buried Shrines | `Azarian, the Forsaken Son` |
| `bone-pits:boss` | The Bone Pits | `Iktab, the Deathlord` |
| `titan-grotto:boss` | The Titan Grotto | `Zalmarath, the Colossus` |
| `spires-of-deshar:boss` | The Spires of Deshar | `Tor Gul, the Defiler` |
| `chimeral-wetlands:boss` | Chimeral Wetlands | `Xyclucian, the Chimera` |
| `jiquani-s-machinarium:boss` | Jiquani's Machinarium | `Blackjaw, the Remnant` |
| `jiquani-s-sanctum:boss` | Jiquani's Sanctum | `Zicoatl, Warden of the Core` |
| `molten-vault:boss` | The Molten Vault | `Mektul, the Forgemaster` |
| `apex-of-filth:boss` | Apex of Filth | `The Queen of Filth` |
| `temple-of-kopec:boss` | Temple of Kopec | `Ketzuli, High Priest of the Sun` |
| `utzaal:boss` | Utzaal | `Viper Napuatzi` |
| `black-chambers:boss` | The Black Chambers | `Doryani, Royal Thaumaturge` |
| `isle-of-kin:boss` | Isle of Kin | `The Blind Beast` |
| `volcanic-warrens:boss` | Volcanic Warrens | `Krutog, Lord of Kin` |
| `journey-s-end:boss` | Journey's End | `Captain Hartlin` |
| `whakapanu-island:boss` | Whakapanu Island | `Great White One` |
| `singing-caverns:boss` | Singing Caverns | `Diamora, Song of Death` |
| `halls-of-the-dead:boss` | Halls of the Dead | `Yama The White` |
| `solitary-confinement:boss` | Solitary Confinement | `The Prisoner` |
| `shrike-island:boss` | Shrike Island | `Scourge of the Skies` |
| `arastas:boss` | Arastas | `Torvian, Hand of the Saviour` |
| `excavation:boss` | The Excavation | `Benedictus, First Herald of Utopia` |
| `heart-of-the-tribe:boss` | Heart of the Tribe | `Tavakai, the Chieftain` |
| `oriath-harbour:boss` | Oriath Harbour | `Odyg, the Watch Sergeant` |
| `slums-of-theopolis:boss` | Slums of Theopolis | `Ursea, Matron of the Slumborn` |
| `cisterns:boss` | The Cisterns | `The Vermin Lord` |
| `plaza-of-patrons:boss` | Plaza of Patrons | `The Profane Colossus` |
| `grand-arena:boss` | The Grand Arena | `Thrax, Cyclops of Trarthus` |
| `eternal-pantheon:boss` | Eternal Pantheon | `Phanos, Last Disciple of Auria` |
| `hallowed-tombs:boss` | The Hallowed Tombs | `Caelus, Blighted Knight` |
| `blighted-crypt:boss` | Blighted Crypt | `Heart of the Blight` |
| `den-of-pleasure:boss` | Den of Pleasure | `Armando, the Showman` |
| `estate-of-the-high-templar:boss` | Estate of the High Templar | `Siro, the Tortured Beast` |
| `cradle-of-the-nine:boss` | Cradle of the Nine | `Paulius, Protector of the Nine` |
| `procession-hall:boss` | The Procession Hall | `Nero, Pontifex of Utopia` |
| `noble-terraces:boss` | Noble Terraces | `Magnus, Gavel of the Saviour` |
| `square-of-the-saviour:boss` | Square of the Saviour | `Lumerius, the Saviour` |
| `asala-s-dream:boss` | Asala's Dream | `Asala, the Divine Sekhema` |
| `doryani-s-dream:boss` | Doryani's Dream | `Doryani, the Prodigium` |
| `tavakai-s-dream:boss` | Tavakai's Dream | `Tavakai, the Ngakuramakoi` |
| `oriana-s-dream:boss` | Oriana's Dream | `Oriana, the Fractured` |
| `nexus-of-nightmare:boss` | Nexus of Nightmare | `The Beast` |
| `stones-of-serle:boss` | Stones of Serle | `Siora, Blade of the Mists` |
| `holten:boss` | Holten | `Sigbert of the Sullied Oath` |
| `holten-estate:boss` | Holten Estate | `Thane Wulfric` |
| `khari-crossing:boss` | The Khari Crossing | `Akthi, the Final Sting` |
| `sel-khari-sanctuary:boss` | Sel Khari Sanctuary | `Elzarah, the Cobra Lord` |
| `galai-gates:boss` | The Galai Gates | `Vornas, the Fell Flame` |
| `qimah-reservoir:boss` | Qimah Reservoir | `Azmadi, the Faridun Prince` |
| `glacial-tarn:boss` | Glacial Tarn | `Rakkar, the Frozen Talon` |
| `etched-ravine:boss` | Etched Ravine | `Stormgore, the Guardian` |
| `cuachic-vault:boss` | The Cuachic Vault | `Zelina, Blood Priestess` |

## Loot filter: in-game checks (Denilson)

The loot filter writes a new `.filter` that the player selects in the game; GGG does not document tools that write filters, so check these on Windows with the game open, and answer in the issue before relying on them:

- [ ] **`Import`:** make `Test.filter` with `Import "NeverSink's filter 2 - 2-SEMI-STRICT.filter" Optional` (the original in the same folder), select it and see whether items are styled as the original does. If yes, set `"loot_filter": {"import_mode": true}` in `settings.json` to try it (the Filter view has no switch on purpose); if not, the copy mode stays (the default).
- [ ] **The selector:** where the game lists filters: Options → Game → Item Filter, or the UI tab? Fix the wording in `src/lib/i18n/locales/*` (`filter.next.steps`) and `docs/install.md` if it is elsewhere.
- [ ] **Reload:** is there a reload button, and does a changed file need the filter chosen again or a restart? Say so in `filter.next.steps`.
- [ ] **A generated file loads:** save one with **Save filter** (with and without **hide useless**), select it, and check the build's bases glow, the currency tiers show, and nothing important is hidden. Pick the original again to go back.
- [ ] **OneDrive:** with Documents redirected, the proposed folder is the one the game uses.
- [ ] **FilterBlade:** upload the saved `.filter` there once (its "local filter" import) and note whether it accepts it.
- [ ] **New patch:** regenerate and re-check after each patch (new item classes or conditions can make a filter line invalid; the generated blocks use only the allow-list in `crates/filter/src/syntax.rs`); when NeverSink releases a new version, update `crates/filter/src/neversink.rs` (tag, commit, sizes, SHA-256 of the seven files: download each from the commit, never trust a hash from elsewhere).
- [ ] **Ask first (optional):** NeverSink (courtesy: the download feature and the FilterBlade link, and whether he has a preset link) and GGG (a tool that writes `.filter` files; the Item Filters API for a later release).

## Cutting a patch (v0.3.x) in a few hours

1. **Fix (rust-developer):** branch `agent/<issue>-<short>` from `origin/main`, fix plus fixture and test, run the [verification](../CLAUDE.md#verification), draft PR. Keep it to the launch-day breakage; anything else waits.
2. **Merge (Denilson):** mark the PR ready for review; **App: Build** builds a test installer on Windows. Install it, re-copy the broken item, check the overlay, merge.
3. **Release (release-manager):** draft release PR bumping to `0.3.x` in the three places plus the CHANGELOG section ([`release.md`](release.md#cutting-a-release)). Denilson merges it.
4. **Tag and verify (release-manager):** annotated `v0.3.x` tag on the merge commit, watch **App: Release** to the end, check `latest.json` shows `0.3.x` and the installer URL answers `200`. Installed apps offer the update on their next start or **Check for updates**.

Several fixes on the same day: batch them into one patch when they are ready together; otherwise ship each as its own `0.3.x`, tags pushed in version order.

## Rolling back `latest.json`

When a release turns out bad, stop it from spreading while the fix is made. Published installers are never replaced; this only points `latest.json` back at the previous good version.

1. Find the **App: Release** run of the previous good tag:

   ```sh
   gh run list -R delehner/exiled --workflow release.yml
   ```

2. Re-run only its **publish** job (Actions → the run → **Re-run jobs** → **publish**, or):

   ```sh
   gh run view <run-id> -R delehner/exiled --json jobs --jq '.jobs[] | select(.name | startswith("Publish")) | .databaseId'
   gh run rerun <run-id> -R delehner/exiled --job <job-id>
   ```

   It uploads that run's installer and signature again and writes `latest.json` for that version (the artifact is kept for 30 days).
3. Check `https://exiledoverlay.com/updates/latest.json` shows the previous version.
4. Fix forward: the next patch gets a **new** version (`0.3.x+1`), never the bad one again. Apps that already installed the bad version stay on it until then (no downgrades).

A whole new run of an old tag rebuilds the installer and is refused by design; only the **publish** job of the original run works.

## Messages players may report

| Message | Meaning | Action |
| --- | --- | --- |
| "poe2scout has no prices for the league … yet" | The league set in Settings is not on poe2scout yet | Wait, or clear **League** once poe2scout lists it |
| "the current league is unknown …" | poe2scout is down or marks no league current, and no league is set | Type the league in **Settings → League** |
| "poe2scout is unavailable right now (…)" | poe2scout down, slow or changed its answers (`unexpected answer`) | Check poe2scout.com; `unexpected answer` for long means its API changed: patch |
| "the trade site is unavailable right now (…)" | Trade site down, in maintenance or overloaded | Wait; `unexpected answer` for long means the API changed: patch |
| "the trade site does not know the league …" | League name differs on the trade site, or the league is not open yet | See [How exiled follows a new league](#how-exiled-follows-a-new-league) |
| "none of the item's mods match a trade stat" | New 1.0 mod wording | Capture the item; patch the stat matching |
| "The clipboard does not hold a Path of Exile item" after Ctrl+C on an item | Item text format changed | Capture; patch the parser |
