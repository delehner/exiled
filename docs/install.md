# Install exiled

exiled runs on Windows 10 and 11, next to Path of Exile 2.

> **exiled is not affiliated with or endorsed by Grinding Gear Games.**

## 1. Download the installer

Download the latest release, 1.0.2: [`exiled_1.0.2_x64-setup.exe`](https://exiledoverlay.com/updates/exiled_1.0.2_x64-setup.exe).

You only download it once: after installing, exiled updates itself (see [Updates](#updates)). The current version is always listed in [`latest.json`](https://exiledoverlay.com/updates/latest.json) (`platforms.windows-x86_64.url`).

### Test builds from CI

To try unreleased changes, CI (workflow **App: Build**, [`app.yml`](../.github/workflows/app.yml)) builds an unsigned NSIS installer on every push to `main` that changes the app (and on pull requests that are ready for review) and attaches it to the run as the artifact `exiled-windows-<commit sha>`. Docs-only changes do not trigger it. Downloading it needs access to this private repository.

1. On GitHub, open **Actions** → **App: Build**, filter by branch `main`, and open the latest run with a green check.
2. Under **Artifacts**, download `exiled-windows-<sha>`.
3. Unzip it. Inside is `exiled_<version>_x64-setup.exe`.

With the GitHub CLI instead:

```sh
gh run list -R delehner/exiled --workflow app.yml --branch main --status success --limit 1
gh run download <run-id> -R delehner/exiled --pattern 'exiled-windows-*'
```

Artifacts expire after the repository's retention period (90 days unless changed in the repository settings; the workflow does not override it). If the latest run's artifact is gone, or `main` has app changes without a build, run the workflow by hand: **Actions** → **App: Build** → **Run workflow** on `main` (workflow_dispatch), or `gh workflow run app.yml -R delehner/exiled --ref main`.

## 2. Run the installer

1. Run `exiled_<version>_x64-setup.exe`.
2. The installer is not signed, so Windows SmartScreen warns about it. Click **More info** → **Run anyway**.
3. Follow the installer. By default it installs for the current user only, under `%LOCALAPPDATA%\exiled`, and adds a Start menu shortcut.

exiled needs Microsoft Edge WebView2, which Windows 10 and 11 already include. If it is missing, the installer downloads and runs the WebView2 bootstrapper (Tauri's default `downloadBootstrapper` mode), so that case needs an internet connection.

## 3. Set up the game

Set Path of Exile 2 to **Windowed Fullscreen** (or **Windowed**) in Options → Graphics. Overlays cannot draw over exclusive fullscreen.

## 4. Use it

exiled starts with Windows, quietly in the system tray, and waits for Path of Exile 2 (turn off **Start with Windows** in the settings if you prefer to start it from the Start menu). While the game is running, a small exiled button (the launcher) appears at the left edge of the main screen and the hotkeys below work; the overlay itself starts hidden and has no taskbar button. Quick answers (the Select item badge, the vendor search's result) appear in a small window next to the mouse that never takes the focus from the game. When you close the game, the overlay and the launcher go away and the hotkeys are released, so F2 and the others reach your other apps again; exiled stays in the tray. Starting it from the Start menu while the game is closed only puts it in the tray (it says **Waiting for Path of Exile 2**), and starting it again while it already runs does nothing.

| Key (default) | What it does |
| --- | --- |
| F2 (mouse over an item in game) | Select item: exiled presses Ctrl+C once in the game to copy the item and reads the clipboard once. By default a small pill appears next to the mouse (the overlay stays closed; over the inventory it sits just below the grid, so it never covers your items): the exiled eye, for gear an arrow (↑ better, = about the same, ↓ worse than what you wear in that slot) and the short price with the currency's icon; for a stack, the price of one. Hover it for the item's name, the full price and its source, and a stack's total. It fades after a few seconds; click it, or press F3, to open the item view. **F2 opens** in the settings switches to the full overlay. When the overlay opens for an item (F2 with **Full overlay**, or a click on the pill), it always lands on the item overview (the **Price** tab), never the craft screen; no setting changes that. Checking a rare's price, the listings and the Wealth update are buttons in the item view, or automatic if you turn them on in **When I press the Select item hotkey**; the craft guide is the **Craft guide** button there. |
| F3 | Shows the overlay, or hides it. |
| F4 | Toggles click-through, so mouse clicks pass through the overlay to the game. |
| Shift+F3 | Switch character: opens the character picker. |
| F7 | Shows or hides the zone guide of the place you are in (see [Active guide](#active-guide)). |
| F10 | Shows or hides the values of your equipped items over the open inventory, at once, with a short "Values: on/off" label. |
| Esc or × | Hides the overlay. |
| Launcher button (click) | Shows the overlay, or hides it, like F3. Drag it to move it. It glows when you select an item. Clicking it sends nothing to the game. |

The overlay has five tabs: **Character** (with the sections **Summary**, **Build**, **Gear** and **Upgrades**), **Price** (the item view), **Guide**, **Wealth** and **Settings**. Craft, the assistant (the **AI** button in the header) and the loot filter open as sub-screens with a **Back** button. The character strip under the header shows who you are playing, with **Switch** (**Choose** when no character is picked).

The overlay first opens next to the launcher. Drag its header to move it and an edge or the bottom-right corner to resize it; exiled remembers its size and place, and the launcher's place, across restarts.

You can change or turn off each hotkey in the settings; see [Hotkeys](#hotkeys).

Currency and uniques are priced with [poe2scout](https://poe2scout.com). Normal, magic and rare items are priced only if you turn on the trade site in the settings.

### Edit the trade search

For a normal, magic or rare item priced with the trade site, **Edit search** under the price lists the filters the search used: the pseudo totals (resistances, life, mana, attributes) and the other matched mods, each with a checkbox and min/max values prefilled with the item's value ± the range from the settings. **Item level**, **Quality** and **Corrupted** are there too, off by default and prefilled with the item's values.

Untick a mod to leave it out, change or clear a min or max (empty = no limit), then click **Search again**: the price, the listing count and the cheapest–most expensive range update, marked "edited search". **Reset** puts back the item's values. When the search finds no listings (or is refused, e.g. by the rate limit), **Edit search** opens right away so you can loosen it; a **Search again** that finds nothing says "No listings for this search" and keeps your edits. Nothing is searched while you type; each click is one search, under the same rate limit as the Select item hotkey (the button shows the wait when the limit is reached; [ADR 0005](adr/0005-trade-search-again-on-click.md)).

Editing needs the overlay to take clicks: if click-through is on, press the click-through hotkey (F4) first. Clicking an input gives the overlay keyboard focus; click the game to go back to it. The Select item and show/hide hotkeys never take focus from the game.

### Build and build cost

Click the **Character** tab under the overlay header. It is the character's hub, in four sections: **Summary** (the active character's card with name, class, level, league and whether the game log confirmed it or you picked it by hand, its equipment and the next upgrade), **Build**, **Gear** and **Upgrades**. The Summary shows as soon as the character's data is read; the **Next upgrade** card is planned separately ("Planning the next upgrade…") and never holds up the rest. If the data is not read in time (15 seconds) or the next upgrade takes too long to plan (90 seconds), the screen says so and offers **Try again**. When no character is confirmed (the log could not tell who plays), the tab shows only **Which character are you playing?** with your characters (class, level, league, last seen) and **New character**; nothing from any character shows until you pick one, and the Guide and Upgrades point you there. In **Build**: in Path of Building (PoE 2), open **Import/Export Build** and copy the build code, then paste it in the box (Ctrl+V) and click **Import**. Paste the code itself: links such as pobb.in or poe.ninja are not opened. exiled shows the class, ascendancy and level, the main skill and the skill groups in **Build**, and the items per slot in **Gear**. Each build belongs to a character profile: the character you pick with **Switch** on the character strip (always on the overlay; hotkey Shift+F3) or the one the game log confirms (see [Game log](#game-log)). It is saved with that profile in `%APPDATA%\com.delehner.exiled\profiles.json` and comes back when you play that character again. A new character starts empty (only the import box); **Copy build from another character** copies another character's build (it lists owner, league and date). After a login, until the log or your pick says who plays, the overlay shows no character's data. **Change build** replaces the character's build, **Remove** unlinks it. A new price check (F2 by default) switches to the Price tab; click **Character** to return.

**Price this build** (in **Gear**) prices every equipped item (a weapon also used as the swap weapon counts once):

- Uniques: poe2scout, the same price in every tier.
- Normal, magic and rare items: the trade site, only if it is on in the settings (otherwise they show "off" and only uniques are priced). Each tier is one trade search by the item's mods; its price is the median of the 10 cheapest listings. Every bound is a minimum, so better rolls also count:
  - **Budget**: only the main mods (pseudo totals for resistances, life, mana and attributes, then explicit mods), at most 3, each at 70% of the build item's value. Implicit, rune and enchant mods are not searched on their own, but the pseudo totals still count implicit and rune lines.
  - **Recommended**: every matched mod at 90% of the item's value.
  - **Ideal**: every matched mod at 110% of the item's value.
  - Weapons are searched by their exact base type. A magic weapon or off-hand whose type exiled can't tell from its name is not priced (its name carries the affixes).

The table shows each slot's three prices and the totals (in divines above one divine). Each tier is priced by its own searches and its total sums its own trusted prices; a tier missing some slots reads "≥ X" with "+N without a price" (hover a cell for the reason). A price is robust to outliers: listings far below the rest (price fixers) are dropped and the 3rd cheapest of the rest is used. A doubtful price (too few listings, one dear listing over a few cheap ones, far above what an item of its level and rarity sells for, or cheaper than a looser tier) shows "?" with its value and reason in the tip, and is left out of the total. Prices from different runs (prices kept by **Price missing only**, or 30 minutes or more apart) are marked **Mixed runs**. Searches run one at a time within the trade site's rate limit, so a build can take a few minutes: the overlay shows which slot it is searching and how long it waits. **Cancel** stops before the next search. Results are reused for 30 minutes, so **Price again** after a cancel only searches what is missing. If the trade site refuses a search (rate limit, error), the run stops and the rest stays "…"; try again later ([ADR 0006](adr/0006-build-cost-searches-on-click.md)). Jewels socketed in the passive tree are not priced yet.

**Passive tree from the log:** import the build once; with **Read game log** on, the passives you allocate or refund while you play are applied to that tree, per character, and **Build** shows "Tree: imported from PoB + N changes from the log" with the last changes. Atlas passives are ignored. The changes are saved in `%APPDATA%\com.delehner.exiled\passives.json`; **Re-import from PoB** (or any new import) starts clean. If a change does not fit the tree (refunding a passive that is not allocated), exiled says the tree may be out of date. The game log has no respec line, so a respec shows as refunds followed by allocations; weapon-set points are not told apart.

### Build guide

With a build imported, click the **Guide** tab. It shows the next steps of the build at your level: passives to allocate, gems to add, swap or remove, and gear to look for. Tick a step when it is done (the marks stay on this computer); ticked steps move to **Show N steps marked done**, where you can untick them, and **Reset progress** (click twice) clears every mark. Gear steps have **Find an upgrade** and **Craft it** links; following them never searches the trade site.

- **Your level:** type it in **My level** and click **Set**, or leave it empty: with **Read game log** on, the guide follows your level and zone from `Client.txt` by itself (nothing from the log leaves your computer unless you accept the **Gameplay** toggle of the telemetry terms, which sends level, areas and deaths as numbers, never names or chat); otherwise it uses the build's level. **Follow game log / build** clears a typed level.
- **Campaign:** at the top of the tab (also without a build), the act you are in, the zone you are in highlighted and each zone's objectives (boss, NPC, quest item, reward, waypoint), checked off from the game log: a zone counts as done once you went past it (the log has no waypoint or quest lines). Needs **Read game log** and **Active guide** on.
- **Stages and levels:** the guide uses Path of Building's passive tree specs, skill sets and item sets as levelling stages, in order. Name them with a level or act ("Level 1-12", "Act 2") to place each stage; without one, passive points are spread between level 1 and the build's level (an estimate), gear uses the item's level requirement, and the first skill set starts at level 1.
- **Passive order:** the first time the guide opens, exiled downloads the passive tree data (about 600 KB, Grinding Gear Games' official export, from `exiledoverlay.com`) and checks it against a hash built into the app. With it, each stage's passives are listed in order as connected paths from your class start, one notable, keystone or jewel socket at a time: life and defence notables and the ones for your main skill's damage (from the skill's name, your main weapon and the damage types the build's notables repeat) come before the rest, keystones when they are close; without the data (offline, or before it is published), each stage lists its passives without order or names, and the guide says so.
- **See the tree in game:** Path of Exile 2 has an in-game **Build Planner** that loads `.build` files from `Documents\My Games\Path of Exile 2\BuildPlanner`. **Save .build** in the guide opens a Save dialog in that folder (in Documents when it does not exist; exiled creates no folder) with the build's name; nothing is written unless you click Save, and Windows asks before replacing a file. The file has the passive tree only (no skills or items, which need data from Path of Building); Path of Building 2's **Import/Export Build** → **Export to in-game build planner** writes a fuller one. The format follows Path of Building 2's exporter; the in-game steps may change with patches.
- **Gear for your level:** the build's items (the last item set in Path of Building) are the long-term **Goal**. For your level (typed, from the game log, or the build's), **Gear for level N** suggests per slot an item you can wear now: rare or magic, same item class, with the slot's main stats (life and resistances first, at most three) at a share of the goal's values that grows with your level (20% early, 70% at the build's level, the budget tier). **Price it** runs one trade search for it (trade pricing on, nothing searched without the click); the goal shows its budget price from the last **Price this build**.

exiled puts an icon in the system tray (notification area; it may be under the ^ overflow arrow). Left-click it to show the overlay; right-click for **Show overlay**, **Settings**, **Check for updates**, **Open log folder** and **Quit** (plus **Waiting for Path of Exile 2** at the top while the game is closed). The tray works with or without the game.

### Upgrades

Open **Character → Upgrades** (with a build imported), or **Compare to my …** on a price check, or **Upgrades** next to a slot in **Gear**. Everything here comes from what the app already has: the build, your last **Price this build**, the last item you price-checked and the poe2scout currency prices. Nothing on this page searches the trade site or reads the clipboard. While the plan is computed it says "Planning the upgrades…"; if the page's data does not load in time (15 seconds) or the plan takes too long (90 seconds), it says so, with a **Try again** button.

- **Compare to my slot**: the last item you price-checked side by side with the build's item in its slot (rings: pick Ring 1 or Ring 2), stat by stat: now, the item, what the build wants. Resistances, life, mana, energy shield and attributes are compared as totals (implicit and rune lines included).
- **Invest here first**: type a budget in divines and click **Update**. exiled picks one option per slot (keep, buy at a build price tier, craft, or the item you checked) that gives the build the most within the budget, and lists the steps in the order to buy, each with its cost, where the price came from, and how (which tier to search, or the craft steps). **Expected** counts crafts at their average cost; **Conservative** at the cost 9 crafts in 10 stay under. The chance the whole plan fits your budget is shown too.
- **By slot**: every option ranked by gain per divine, with the stats that change most.

Gain is a stat score against what the build wants, not simulated damage: each stat counts up to 125% of the build's value (life counts 1.5×), and resistances and attributes count only up to the build's total, so extra fire resistance on a ring can cover the boots but nothing beyond what the build needs. Slots count your captured gear (Character → **Gear**); slots without captured gear count as empty, so the plan says where to spend first to reach the build. Without a build price there are no buy options: open **Gear** and click **Price this build**. Craft options come from the same planner as Craft (the first time, exiled loads the crafting data, which can take a few seconds; each slot gets a shorter search than Craft, so its plan may differ slightly from **Craft** for that slot).

### Loot filter

**Upgrades → Loot filter** helps you build a loot filter for Path of Exile 2 and optimizes the one you use. Windows only for saving.

1. **Your filter folder.** The first time, exiled proposes `Documents\My Games\Path of Exile 2` (Windows' Documents folder, so a OneDrive-redirected one is followed) and reads nothing until you click **Use this folder** (or **Choose another…**). The choice is saved in `settings.json`. exiled lists the `*.filter` files at the top of that folder (not `OnlineFilters`), reading them read-only and without locking, at most 5 MiB each; nothing from them leaves your machine.
2. **Start from.** **My filter** (one of your files) or **NeverSink's filter**: his PoE 2 filter (MIT license, [GitHub](https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2)) at the strictness you pick, downloaded only when you click **Download**, checked against a hash built into exiled and kept in the app's cache folder (never in the game folder). His credits stay in the file. Styles other than the default and custom sounds are in FilterBlade.
3. **What exiled adds**, at the top of a copy of that filter: your build's bases and the rare items of its item classes (colours that do not clash with NeverSink's), currency price tiers (top from 1 Divine Orb, mid from 10 Exalted Orbs, poe2scout prices of that day) and your build's uniques worth a tier, and, only if you turn it on, **hide useless**: Normal and Magic weapons and armour of classes your build does not wear, from the area level you set (65 by default), never currency, uniques, rares, gems or maps. Check the **preview** (each block's text) before saving. Filters cannot tell uniques on the same base apart, so a unique base is highlighted for all of them. Without an imported build or without poe2scout prices, the blocks that need them are left out, with a note.
4. **Save filter** opens a Save dialog in your filter folder with `exiled - <original name>.filter`; nothing is written unless you confirm, Windows asks before replacing a file, and exiled creates no folder. The original file is never modified. Generate again to refresh prices or after a new build.
5. **In the game** (exiled does not do this for you and sends nothing to the game): **Options → Game → Item Filter**, choose the new filter and reload it. To go back, choose your original again. The game's own item filter rules apply: if something looks wrong, select the original.

**Open FilterBlade** opens [FilterBlade](https://www.FilterBlade.xyz?game=Poe2), NeverSink's filter editor (a separate site, not ours): exiled sends it nothing; you can upload the saved `.filter` there to customize it. GGG's Item Filters API (an account-synced filter over OAuth) is planned for a later release.

### Vendor search and "For your build"

At the bottom of **Upgrades**, **Vendor** makes a search for a vendor window from your build:

- **Upgrades for my build**: movement speed, the resistances, life and other stats your build's items have, and their base types, most valuable first.
- **Good crafting bases**: your build's base types (not uniques), normal or magic only, at the item level the crafting planner needs for the build's tiers (the first time, exiled loads the crafting data).

Turn terms on or off with the checkboxes; terms that don't fit the game's 250-character search limit are marked **no room**. Click **Copy**, open the vendor in the game, click its search box and paste (Ctrl+V): the game highlights the matching items. exiled only puts the text on your clipboard when you click **Copy**; it does not type into the game unless you turn on the **Vendor search hotkey** (see [Hotkeys](#hotkeys)).

With **Vendor search hotkey** on in the settings (off by default), you skip the copy and paste: open the vendor window in the game, press the hotkey (default **F6**) and exiled fills the game's search box with the search of the last preset and terms you picked here (or **Upgrades for my build**, every term on, if you picked nothing since exiled started). Without an imported build it only shows a message and sends nothing. The result (**Search applied**, or why nothing was sent) shows for a couple of seconds next to the mouse; the overlay does not open.

When you price-check an item (a vendor item too, with the same single key press), the item view adds a **For your build** line: **Upgrade** (better than the build's item in a slot, by the same stat score as Upgrades), **Crafting base** (the build's base, normal or magic, at a high enough item level), **Useful** (most of the stats the build wants in a slot) or **Not useful**, with the reason. It uses the item you just checked and the build in memory: no new search.

The assistant can give you the same search (`vendor_search_string`); copy it from the chat or with **Copy** here.

### Craft plans (buy vs craft)

From the item view of a normal, magic or rare item click **Craft guide**; from a slot of your build in the Character tab (Summary, Gear or Upgrades) or a gear step of the Guide click **Craft** (not for uniques: they are bought, never crafted); Craft's start screen also takes a custom item (class, base, item level and the mods you want). exiled finds the cheapest ways to craft that item from a new base with the currencies the crafting data knows, and shows up to five, cheapest first:

- each with its mean cost, p50 and p90 (half and nine in ten of the crafts cost less), the chance per attempt, the chance to finish within your **Budget** (when you set one) and the risk (how much the cost spreads);
- **best policy** is the optimal plan that decides at every step what to use next; the others are fixed recipes (transmute → augment → regal → exalt, essence spam, chaos spam, omens...). Click a plan for its steps; decision points ("If…", "Otherwise", "Start over") are highlighted.

Uncheck stats you don't need, pick the worst tier you accept, set the item level, a budget, or under **Currencies** the ones you have (only those are used), then click **Plan** again. **Cancel** stops a long plan and shows what it priced so far. Stat lines the crafting data does not know are listed and left out.

**Buy vs craft** compares the best plan with a buy price: the slot's prices from **Price this build**, or the price check's price for a checked item. **Search buy price** runs one trade search for that item, only when you click it and only with the trade site on.

Each plan search has a time budget that covers every step, the exact evaluation of each recipe included: when time runs out, the plans ranked so far are shown. The crafting data for Conquerors of Wraeclast comes from game patch 1.0.0.2.4, published on exiledoverlay.com and downloaded when Craft first needs it ([`data/README.md`](../data/README.md)). Every number is an estimate: the game files only say which mods can roll, not how often, so mods are taken as equally likely (the label says where the weights come from), and currencies are priced with poe2scout (currencies without a price are not used). Planning never sends a request to the trade site.

### Settings

The **Settings** tab (or **Settings** in the tray menu) has six sections. **Reset to defaults** in General, Hotkeys and In game puts back only that section's settings, never one that reads or sends data.

**General**

- **League**: the league prices come from, picked from the list of leagues running now (from the trade site when trade is on, else poe.ninja and poe2scout; Standard and Hardcore last; refreshed when the game starts, every 30 minutes while it runs and when Settings open). **Current league** (default) follows the only league running: when a new league starts, exiled switches by itself within about 10 minutes, without a restart; with two leagues running at once (on 1.0 the Early Access league stays playable beside the new one), the trade site's newest (poe2scout's current one when trade is off; if poe2scout has no prices for it yet, currency and unique checks say so instead of showing another league's); Standard when only Standard and Hardcore are listed; a hardcore league only when nothing else is listed, and Settings says so. **Other…** takes any name typed as the trade site shows it: rare prices from the trade site use it right away, currency and unique prices come back once poe2scout has them.
- **Language** (the overlay's) and **Game client language** (**Auto** detects it from the item text), **Currency** (the default unit for prices and budgets), **Text size** (90% to 130%) and **Start with Windows** (on by default).
- **UI scale**: makes the overlay's text and controls bigger (90% to 150%, default 100%). Try 125% on 1440p and 150% on 4K.
- **Read game log (Client.txt)**: on by default (since 1.0.2; an update from an older version turns it on once). See [Game log](#game-log).
- **Client.txt path**: the path to `Client.txt`, used when the game log is on. Leave it empty to look in the default folders.

**Hotkeys**

- Each hotkey's key: Select item, show/hide overlay, click-through, switch character, vendor search, show/hide zone guide and show/hide equipped values. See [Hotkeys](#hotkeys).
- **F2 opens**: **Mini badge** (default) or **Full overlay**: what the Select item hotkey shows. With the mini badge, currency and other stackables are priced on the press (poe2scout or poe.ninja, never the trade site); gear is priced on the press too while **Check the price automatically** is on (the default). A guided gear capture always uses the overlay.
- **When I press the Select item hotkey**: by default the key selects the item and checks its price. **Check the price automatically** is on by default (since 1.0.2; an update from an older version turns it on once) and is the only way to stop the press from pricing; **Show the trade listings** and **Update Wealth when I select a currency** are off by default. Opening the craft guide is never one of them: it is always a click on the item view's **Craft guide** button. A rare's trade search happens on the press only with the price or the listings on.

**In game**

- **Inventory icons**: on by default. Each time you press Select item over an item in the inventory (opened with its key, the stash or a vendor) or over an equipped item, exiled remembers it at that cell or equipment slot; when you open the inventory in the game (**Inventory key**, `I` by default; click the field and press the key to change it), those places show ↑ = ↓ and a short price (a dot when there is neither yet). Equipped slots you did not press show the price of your captured gear (Character → **Gear**), when it has one. Click an icon to see that item's result in the overlay again (no new search; the game keeps the focus); clicks anywhere else go to the game. The icons hide when you close the inventory with its key or Escape, when you leave the game (they come back when you return, as the game keeps the inventory open) and when the cursor stays away from the inventory for 4 seconds (they come back with it). exiled cannot see the inventory: if you close it another way (its close button, another panel), the icons show only while the cursor is over where it was, until the next Escape. While you type in the chat (opened with Enter, closed with Enter or Escape) the inventory key is a letter and changes nothing. exiled keeps track of the inventory from what it observes: the inventory key opens or closes it; Escape, Space, a click on its close button (X) or off the panel, and a zone change close it; leaving the game or moving the cursor away only hides the icons; and a Select item press on an item of the inventory or of your equipment proves it is open (this also puts things right if exiled missed a key). Changing the **Inventory key** starts it over as closed. **Clear** forgets the items, and closing the game does too. exiled only notices that the inventory key, Escape and Enter go down while the game runs, and while the inventory is open Space (the game's "close all panels") and where you left-click: a click on the panel's close button (X) or anywhere off the panel, Space and a zone change hide the icons. While the inventory is open it also reads the cursor position and which window is in front: the keys and clicks still reach the game, nothing is sent to it, no other key is looked at and nothing is read from the screen ([ADR 0012](adr/0012-passive-inventory-key.md), [ADR 0015](adr/0015-inventory-closes-on-x-click-space-zone.md)). If the icons do not line up (another UI scale), click **Calibrate**, open the inventory and click the centre of the top-left and of the bottom-right cell.
- **Active guide**: on by default (needs **Read game log**), with its categories (**Zone**, **Level**, **Reminders**, **Maps**) and **Don't repeat for (s)**. **Zone guide window**: **Horizontal** or **Vertical**, and **Reset position**. See [Active guide](#active-guide).
- **Show the launcher button**: on by default. Turn it off to hide the launcher; F3 and the tray still show the overlay.

**Privacy** (every setting here that sends something says what and when)

- **Price rares with the trade site**: on by default (since 1.0.2; an update from an older version turns it on once). Uses the Path of Exile 2 trade site's unofficial API, which is rate-limited: one search and one fetch per press, and exiled waits when the site asks it to. Searches happen when you press the Select item hotkey (while **Check the price automatically** is on) and when you click (**Price**, **Listings**, **Search again**, **Price this build**); the stat list is downloaded once when you turn it on ([ADR 0002](adr/0002-trade-api-optional.md)).
- **Value range ±%**: how far each mod value can vary in the trade search (1 to 50, default 10).
- **Copy the item for me**: on by default. See [Hotkeys](#hotkeys).
- **Vendor search hotkey**: off by default. See [Hotkeys](#hotkeys).
- **Telemetry**: off by default. See [Crafting telemetry](#crafting-telemetry-optional).

**AI**

- Your Anthropic API key, the model and the three sharing options, all off by default. See [Assistant](#assistant).

**About**

- The version, **Check for updates** (see [Updates](#updates)) and the support page.

Settings are saved to `%APPDATA%\com.delehner.exiled\settings.json`.

### Item view, listings and buying

The key copies the item and opens the **item view** (the **Price** tab): name, base, item level and the mods with their tier, a price (when checked) and five buttons.

- **Filters**: the trade search editor (see below). Nothing is searched while you edit.
- **Price**: the price lookup the key used to run by itself (one search and one fetch for a rare; poe2scout for currency and uniques). The price shows big, with a strip of the cheapest listings, a confidence bar (how many listings it rests on) and the **For your build** chip; the (i) buttons explain each number.
- **Listings** and **Buy**: the listings of the search, cheapest first, ten at a time (**Load more** fetches the next ten). Each shows the price with its currency, how long ago it was listed, whether the seller is online when the trade API says so, and its mods (the ones your search asked for are highlighted). **Copy whisper** puts the seller's whisper text, as the trade API gave it, on your clipboard (your clipboard is not put back: it is your copy). **Open on trade site** opens the official trade page of this exact search in your browser.
- **Craft guide**: opens Craft with this item as the source. In **Buy vs craft**, **See listings** shows the same list for the item.
- **Update in Wealth** (for a stack of currency, e.g. `Stack Size: 15/40`): sets that currency's count in Wealth to the stack, or adds the stack to it (pick **Replace count** or **Add to count**; a stack in one stash cell is only part of your total), records the time and offers **Undo**. Wealth shows how long ago each count was updated, and the gear value is what your equipped items are worth (your captured gear's price, or the F2 price of an item you used as your current item), by itself. **League** shows the stash's currency plus the gear of all your characters in the league; **Character** shows only the active character's gear (remembered; empty until your character is confirmed).

Buying never touches the game: exiled does not open the in-game market, type, paste or click for you. Paste the whisper in the game's chat yourself, or finish on the trade site. Trade searches only run on your click, or on the key press if you turned it on above, one at a time under the trade site's rate limit.

## Hotkeys

| Hotkey | Default | Why this key |
| --- | --- | --- |
| Select item | F2 | One key, away from the keys you move and cast with; Path of Exile 2 does not bind it. Easy to reach with the left hand while the right hand keeps the mouse on the item. |
| Show/hide overlay | F3 | Next to the price check; not bound in the game. |
| Click-through | F4 | Next to it; not bound in the game. |
| Switch character | Shift+F3 | Next to show/hide overlay; every free single F-row key is already a default or a fallback. |
| Vendor search (opt-in) | F6 | Off until you turn on **Vendor search hotkey**. A free F-row key: Path of Exile 2 binds only F1 and F8, and Awakened PoE Trade and Exiled Exchange 2 use F5 and F9. |
| Show/hide zone guide | F7 | A free F-row key (F11 if F7 is already one of your hotkeys). |
| Show/hide equipped values | F10 | A free F-row key. Shows or hides the values of your equipped items over the open inventory at once, with a "Values: on/off" label. |

The defaults never use keys players move or cast with ([ADR 0008](adr/0008-default-hotkeys-off-gameplay-keys.md)): not the left-hand cluster (Q W E R T, A S D F G, Z X C V B), WASD, the number row 1–5, Space, Tab or \`, nor any key Path of Exile 2 binds by default (it binds F1 and F8 in the F row). F5 and F9 are left free because Awakened PoE Trade and Exiled Exchange 2 use them for chat commands.

Earlier versions used Alt+D and Alt+Shift+T, then Ctrl+D, Ctrl+Shift+D and Ctrl+Shift+Y. D is a movement key (WASD) and those clashed with the game. When you update, each hotkey still on one of those old defaults moves to the new default; a hotkey you changed yourself is kept.

To change a hotkey, open the settings, click the hotkey and press the new keys (Esc cancels). Letters and digits are taken as printed on your keyboard layout (QWERTZ, AZERTY); × turns it off and **Reset to defaults** puts back the defaults. While you press the new keys the hotkeys are paused, so pressing the current key records it instead of running it. You can pick any key; the settings only refuse what would break something:

- keys without Ctrl or Alt (they would fire while you type in chat); F1–F12 alone are fine;
- the Windows key, Enter, Esc and Backspace;
- any Ctrl+C combination (exiled presses Ctrl+C itself; Ctrl+Alt+C is the game's advanced copy), Ctrl+V, Ctrl+X, Ctrl+A, Ctrl+Z, Ctrl+F (stash search), Alt+F4, Alt+Space, Alt+Tab and Ctrl+Alt+Delete;
- C with any modifier for the price check (exiled presses C itself);
- a key already used by another exiled hotkey (the hotkey you are changing is the one refused).

They warn, and still let you save, when the key is one you move with (WASD, the arrow keys, Space), one of the left-hand keys (Q E R T, F G, Z X C V B, 1–5, Tab, \`) or a key Path of Exile 2 binds by default (for example U, I, P, F1, F8), with any modifier, and for Ctrl+Alt combinations (AltGr on many keyboard layouts). The game defaults come from the `[ACTION_KEYS]` section the game writes to `Documents\My Games\Path of Exile 2\poe2_production_Config.ini`; if you rebound the game's keys, check yours.

Global hotkeys work in every app while exiled runs (F2 renames files in Explorer, F3 searches in browsers, for example). Change or turn off any you need elsewhere.

**Copy the item for me** (on by default): when you press the Select item hotkey with the mouse over an item, exiled presses Ctrl+C once in the game so the game copies the item, then reads the clipboard once ([ADR 0007](adr/0007-one-key-price-check.md)). It does this only when Path of Exile 2 is the window in front, only on your key press, and sends nothing else: no other key, no repeat, no click, no mouse movement. If the clipboard does not change (no item under the mouse), exiled reads it as it is. After an update or a first install, the overlay says once that this setting is on (dismiss it with ×). If you are holding Ctrl for the hotkey (a Ctrl+… hotkey you set), exiled only adds the C; if you hold Shift or Alt for it, exiled releases them first so the game sees Ctrl+C, and the game then treats them as released until you let go of them. Turn the setting off to copy items yourself: press Ctrl+C over the item, then the Select item hotkey, which then only reads the clipboard. Windows only.

**Vendor search hotkey** (off by default, [ADR 0010](adr/0010-vendor-search-hotkey.md)): when you press its key (F6 unless you changed it) with the setting on and Path of Exile 2 as the window in front, exiled saves your clipboard text, writes the vendor search of the **Vendor** section (see [Vendor search](#vendor-search-and-for-your-build)), sends **Ctrl+F, Ctrl+A and Ctrl+V once each** to the game (open the search box, select what is in it, paste over it) and puts your clipboard back after a moment. The game highlights the matching items on your screen only: nothing goes to the game's servers. It does nothing else: no Enter, no click, no repeat, no timer, and a press with the game not in front or the setting off does nothing. Without an imported build, or with every term turned off, a short message appears next to the mouse and nothing is sent. If your clipboard held something other than text (an image), it is not put back, and if you copy something yourself during the press, yours is kept. A press while another one (a price check) is running, or within a moment of the last one (a held key), is ignored. If F6 was already one of your other hotkeys in an older settings file, the vendor search takes F7 (or F10, F11) instead. The key itself cannot be Ctrl+F, Ctrl+A or Ctrl+V. As with the price check, the game running as administrator blocks the keys (Windows). Windows only.

### Game log

With **Read game log (Client.txt)** on, the overlay shows a small line under the header with your character's level and class, the current zone and its area level, e.g. "Level 12 Monk · Clearfell (area level 8)".

The log does not say which character you picked on the character select screen, so exiled works it out from the lines it already shows: the level-ups of a character you already have (a new name is asked about once, "Is this you?", and saved only after your yes, so a party member's level-up is never taken for yours), the zone you log back in to and the death line of a character you already have. After a login or a relog, when the first zone is the last zone of the character you played before, and no other character matches, that character is confirmed again by itself. When the zone can't tell (another character was last there too, or it matches nobody), a small **Which character?** popup appears over the game with the league's saved characters, **Another / new character** and ✕ (until the next login); it never takes the focus from the game, shows together with the F2 badge, the inventory icons and the overlay, and the active guide waits for your answer. The character it finds gets a local record (name, class, level, last zone), never sent anywhere; other players' names are never kept. Meanwhile you can pick a known character or type a name, class and level in the status line.

What exiled does with the log:

- It reads the game's own log file, `Client.txt`, once a second while the setting is on. Turn it off and reading stops.
- It only reads: the file is opened with shared read access, never locked, written or truncated, so the game keeps writing it as usual. Reading the log never makes exiled do anything in the game.
- It only uses level-up, zone, area-level and passive allocated/refunded lines; everything else in the file is skipped. At start it reads the last 512 KiB to find where you are; it never goes through the whole history.
- Nothing read from the log leaves your machine.

### Active guide

With **Read game log** and **Active guide** on (the second one is on by default), exiled shows one short line in the mini HUD, centered a fifth of the way down the game (below the zone name and the boss life bar), while you play, and never opens the overlay for it:

- **Zone:** entering a campaign zone shows its step (the first objective, "WP" when it has a waypoint, the next zone); in town, the next zone of the route.
- **Level:** a level-up shows the passive point to spend and the gems your imported build adds at that level.
- **Reminders:** the ascendancy trial once it is open (until the log shows your ascendancy), a quest reward waiting when you get to town, an optional zone you skipped, "did you take the waypoint?" when you leave a zone you come back through, and, only after two minutes standing in town, what is still pending (a reward, the trial, passive points the log saw you earn and not spend).
- **Maps:** entering an endgame map shows its layout, its boss (and the campaign boss it fights like) and a tip; entering a content area (Breach, Delirium, Expedition, Ritual, Abyss, the trials, citadels, pinnacle fights, Precursor Tower, unique maps) shows one line with the mechanic's goal or risk.

Each prompt stays until you act on it: **✓ Done** marks the step done (checked on the Guide tab), **✕ Dismiss** hides it until the next zone or level, and it closes by itself once the log shows the step done (you left the zone forward, spent the point, did the trial). A new zone's prompt takes its place; the replaced one stays under **Open prompts** on the Guide tab. One shows at a time and a few wait. Closing the game hides it; it comes back on the next start if still pending. The guide also survives a restart of exiled, an update or a reinstall: once your character is confirmed, the zone guide comes back by itself for the place you are in, with your marks (kept per character on this computer), without waiting for a new zone or F7. A place (zone, town, map, content area) shows its title and its top three highlights, with "+N" for the rest; a level-up or reminder shows two lines (what and where, then what to do or a tip). Clicking the title opens the overlay on the Guide tab without taking the focus from the game; clicking a highlight ticks it. **F7** (or **Zone guide** in the tray, or **Show in game** on the Guide tab) brings a dismissed guide back; **Move** lets you drag it, and the layout button switches to a tall panel with every highlight (**Zone guide window** in Settings → In game resets its place). The guide has its own window: it shows together with the Select item badge, the inventory icons, the toasts and the overlay, and none of them hides it. Turn each category off in Settings (Zone, Level, Reminders, Maps), and set how long the same prompt stays away (**Don't repeat for**, 90 s by default). Unknown zones and maps show nothing. The campaign and map notes are exiled's own short summaries (zone and boss names as the game writes them), checked against the community wiki; areas added by a later patch show nothing until the data is updated. Nothing from the log is kept, logged or sent anywhere.

Where it looks when **Client.txt path** is empty:

| Install | `Client.txt` |
| --- | --- |
| Steam | `C:\Program Files (x86)\Steam\steamapps\common\Path of Exile 2\logs\Client.txt`, plus the same folder in every other Steam library (from Steam's `steamapps\libraryfolders.vdf`) |
| Standalone (GGG installer) | `C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\logs\Client.txt` or `C:\Program Files\Grinding Gear Games\Path of Exile 2\logs\Client.txt` |

For any other folder, paste the full path in **Client.txt path**.

Limits: only the English game client's messages are recognised. The log has no character id, so a party member's level up would show too. The line formats come from community tools and have not been checked against every patch yet.

### Assistant

The **AI** button in the overlay header opens the assistant (or **Ask the assistant** on a price check, which fills in a question about that item; nothing is sent until you click Send): ask about your build, item prices, upgrades or levelling in your own words. It answers with numbers from exiled's own tools (poe2scout prices, the trade site, your build and its last price) and lists the tools it used under each answer, with where the numbers came from. It never guesses a price.

Set it up once:

1. Open **Settings → AI** and click **Get a key**: Anthropic's key page opens in your browser. Create a key there (you need an Anthropic account with credit; you pay Anthropic for what you use, exiled charges nothing and hosts no AI).
2. Paste the key in **API key** and click **Save**. It is kept in the Windows Credential Manager (as `anthropic-api-key.exiled`), never in `settings.json` or the log, and sent only to Anthropic. **Remove key** deletes it.
3. **Model**: `claude-sonnet-5-5` by default; `claude-haiku-5-5` is faster and cheaper, `claude-opus-5-5` stronger and slower. Any model id Anthropic accepts can be typed.

What it does and doesn't do:

- It runs only when you send a question. Nothing else (a hotkey, the game log, a timer) starts it. **Stop** cancels an answer; **New chat** forgets the conversation (it is kept in memory only, never saved).
- Each question sends Anthropic your message, your imported build, and the items and prices the assistant looks up. It never reads the clipboard or the screen and never sends anything to the game.
- **Let the assistant search trade** (off by default): with it on, and **Price rares with the trade site** on too, the assistant may run one trade search per question, for the first item it prices, within the trade site's rate limit and without retries. Off, it prices rares only when you price-check them.
- **Share level and zone with the AI provider** (off by default): with it on, and **Read game log** on too, your level, class or ascendancy and current zone with its area level are sent to Anthropic when the assistant looks at your build or guide. Nothing else from the log, and never your character's name. Off, it asks you for your level.
- **Share passive changes with the AI provider** (off by default, separate from the one above): with it on, and **Read game log** on too, the names of the last passives you allocated or refunded, and your live passive tree, are used by the assistant and sent to Anthropic. Never your character's name. Off, the assistant sees only the tree imported from Path of Building.
- It never starts **Price this build**: it uses the last build price, or asks you to click the button.
- Guide, upgrade and crafting answers come from the same features as their views: the guide's next steps, the upgrades plan for a budget and Craft's planner.

### Crafting telemetry (optional)

Off by default. On the first run, and again when the terms change, the overlay shows a short consent screen: **Accept all** turns on every kind of data at once, **Choose** shows one switch per kind (all off) and **Save choices** keeps exactly those, **Not now** leaves everything off; it also links to the [Terms](https://exiledoverlay.com/terms/) and the [Privacy policy](https://exiledoverlay.com/privacy/). Nothing is sent before you click. Later, **Share anonymous data to help improve exiled** in Settings → Privacy opens the terms, with one toggle per kind of data (**Craft**, **App usage**, **Gameplay**), all off; nothing is sent until you accept them. With **Craft** on, the items you price-check are sent as parsed data (class, base, item level, rarity, modifier stat text without numbers; never names, values, account, character, clipboard text or the game log), and a craft is recognized when you check the same item before and after using a currency. Uncheck the box to stop at once; **Delete my shared data** in the settings removes what your installation sent. Without it, crafting odds use only data on your computer. Details: [`telemetry.md`](telemetry.md).

### Updates

Released versions update themselves, with your consent ([ADR 0003](adr/0003-auto-update.md)). exiled checks `https://exiledoverlay.com/updates/latest.json` at startup and when you click **Check for updates** in the settings or in the tray menu. When a newer version exists, a small banner offers **Install and restart**; nothing is downloaded until you click it. The installer runs with a progress bar and reopens exiled. Dismiss the banner (×) to keep the current version for now. Test builds from CI check too, and offer the latest release when it is newer than the build.

### Quit

Right-click the exiled tray icon → **Quit**.

## Uninstall

Windows Settings → **Apps** → **Installed apps** → exiled → **Uninstall**, or run the uninstaller in the install folder. To remove your settings and logs too, delete `%APPDATA%\com.delehner.exiled` and `%LOCALAPPDATA%\com.delehner.exiled`.

## Troubleshooting

| Problem | Fix |
| --- | --- |
| A hotkey does nothing | Another app already uses that key. exiled keeps running without it: the tray menu shows e.g. "F2 unavailable (used by another app)", the tray tooltip lists it, and the overlay shows a warning (open it from the tray; you can dismiss it with ×). Pick another key in the settings, or close or rebind the other app and then quit exiled from the tray and start it again. |
| The price check shows an old item, or "not an item", with the mouse over an item | The game did not get exiled's Ctrl+C. Check that **Copy the item for me** is on and the game window is in front (click it once). If the game runs as administrator, Windows blocks exiled's key press: run the game normally, or turn the setting off and press Ctrl+C yourself before the hotkey. |
| The overlay does not show over the game | Switch the game to Windowed Fullscreen or Windowed. |
| "The clipboard does not hold a Path of Exile item" | With **Copy the item for me** off, hover the item in game and press Ctrl+C before the Select item hotkey. |
| "No Path of Exile item found" | Hover the item in the game window (not the chat box) and press the Select item hotkey again. |
| "trade rate limit reached; try again in Ns" | The trade site limits how often you can search. Wait the shown number of seconds. |
| "poe2scout has no prices for the league … yet" | Normal in the first hours of a league. Try again later; once poe2scout lists the league, clear **League** in the settings. |
| "the current league is unknown …" | poe2scout is down or marks no league as current yet. Type the league in **League** in the settings. |
| "poe2scout is unavailable right now (…)" | poe2scout is down or slow. Currency and unique prices come back by themselves; rare prices from the trade site still work. |
| "the trade site is unavailable right now (…)" | The trade site is down, in maintenance or overloaded (common at a league start). Try again in a few minutes. |
| "the trade site does not know the league …" | The league name differs on the trade site, or the league has not opened yet. Type the league as the trade site shows it in **League** in the settings. |
| "…priced with the trade site, which is off" for a rare | Turn on **Price rares with the trade site** in the settings. |
| "Game log not found" | The game is not in a default folder. Set **Client.txt path** in the settings to the full path of `logs\Client.txt` in the game folder. |
| "Waiting for the game log" | The file does not exist yet at that path: start the game once, or fix the path. |
| Wrong character, level or class shown | Switching characters writes no line to the log: exiled confirms the character from the zone you log in to, or asks **Which character?** over the game. Pick the right one there or with **Switch character** (Shift+F3); the next level-up of a known character also corrects it. |
| Level or zone stays "?" | Nothing was logged yet since exiled started reading: change zone or level up. A client in another language is not supported. |

### Log file

exiled writes what goes wrong (a hotkey taken by another app, an invalid settings file or hotkey in it, a Ctrl+C the game did not get, a failed price lookup or update check, a crash) to `%LOCALAPPDATA%\com.delehner.exiled\logs\exiled.log`. Right-click the tray icon → **Open log folder** to open it. The file is capped at 1 MB; when it fills up it becomes `exiled.log.1` (replacing the older one) and a new `exiled.log` starts, so the logs never take more than about 2 MB. Times are in UTC.

If exiled crashes, the log keeps one `ERROR panic:` line with the exiled version, the Windows version, where in the code it happened and the error message, with any quoted text removed. The first line of each session has the exiled and Windows versions too.

The log never holds clipboard text that is not an item, nor keys or tokens. Attach `exiled.log` (and `exiled.log.1`, if there is one) when you report a problem.

For more detail, set the environment variable `EXILED_LOG` to `debug` (for example `setx EXILED_LOG debug` in a terminal), then quit exiled from the tray and start it again. Remove the variable (or set it to `info`) to go back to the default. Other values: `warn`, `error`, `trace`, `off`.
