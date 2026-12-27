# Changelog

All notable changes to exiled are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/) numbers with its own bump policy: MAJOR = a big overlay change, MINOR = a new league, PATCH = changes within a league ([docs/release.md](docs/release.md#versioning)).

The section of a release (`## [X.Y.Z] - YYYY-MM-DD`, up to the next `## ` heading) is the fallback for the update notes shown in the app when the release tag has no message ([`docs/release.md`](docs/release.md)). Keep it player-facing, and keep link reference definitions out of this file: they would end up in the notes of the last section.

## [Unreleased]

### Added

- A local diagnostic in `exiled.log`: every 10 seconds while the game runs, one line with what the app holds (handles, threads, memory, sockets, windows) and whether its main thread still answers, and the startup line now names the build. It stays on your PC, and it is **not** a fix for the whole-PC freezes some players saw; it only shows what was happening the next time.

## [1.0.2] - 2026-12-14

Faster upgrades and a character summary that no longer gets stuck.

### Changed

- **In-game windows in the v2 look:** the F2 badge and the inventory price icons are now the round v2 badges (green or amber tint for a better or worse item, the price in gold, a Lucide dash in place of a text glyph), and the guide window uses the v2 card (rounded corners, inner frame, round buttons). Same sizes as before, still click-through outside their buttons.
- **F2 prices every item by default:** pressing the Select item hotkey over any item now checks its price with no extra click (currency and uniques with poe2scout or poe.ninja; normal, magic, rare and unique gear with one trade search and one fetch per item (pressed again within 10 minutes, its answer comes back with no request), within the trade site's rate limits, in the selected league). **Check the price automatically** (Settings → Hotkeys) and **Price rares with the trade site** (Settings → Privacy) are on by default and are the way to turn it off ([ADR 0016](docs/adr/0016-game-log-and-price-check-on-by-default.md)).
- **Read game log is on by default:** the level, zone and passive tree from `Client.txt` work from the first start. The file is still read-only, never copied, and nothing from it leaves your PC; turn it off in Settings.
- **One-time change on update:** an install updated from 1.0.1 or earlier gets these three settings (game log, automatic price check, trade pricing) turned on once, because older settings files cannot tell "never chosen" from "turned off". Nothing else in your settings changes (hotkeys, inventory key...), and if you turn any of them off again, that choice stays.
- **One-click telemetry consent:** the first run (and a terms change) shows a short consent screen with **Accept all**, **Choose** (one switch per kind, then **Save choices**) and **Not now**, plus links to the Terms and the Privacy policy; it replaces the small question at the bottom of the overlay. Telemetry stays off until you click, and each kind of data stays revocable in Settings › Privacy.
- The README and the install and architecture guides describe what 1.0.2 ships, with the 1.0.2 installer link.

### Fixed

- **The character summary no longer stays on "Loading…":** it shows right away, and the next-upgrade card loads on its own, with its own "Planning the next upgrade…" line.
- **Faster crafting plans for upgrades:** the crafting planner's time budget now also covers the exact evaluation of a plan, so each slot takes about 1.5 s; the full upgrades report of a real character went from 33 s to 13 s, with the same best plans.
- **Summary, Upgrades and the Character tab never wait forever:** each has a time limit on loading and a "Try again" button when something fails or takes too long.
- **Your settings stay as you saved them:** a save from one screen (the item view's stacks, a one-time notice) could put back older values of other settings, such as the inventory key going back to I. Each save now changes only what that screen changed.
- **Inventory prices come back on their own:** pressing Select item on an item of your inventory or equipment now tells exiled the inventory is open, so the prices show even if exiled missed the key. Only a press right on an inventory cell or an equipment slot counts, so something copyable in the game world where the panel would be no longer draws the icons over the game.
- **Every in-game window is independent:** the guide window (the map guide too), the inventory price icons, the F2 badge, the toasts, the "Which character?" question and the overlay each open and close on their own; opening one no longer hides or blocks another, with one exception: as in 1.0.1, opening the overlay hides the F2 badge, the guide window and the "Which character?" question (they sat on top of it and took its clicks, and the question showed next to the overlay's own picker); the guide and the question come back when it closes, and "See in the guide" no longer leaves the pill over the overlay.
- **One price badge per item:** pressing Select item on an item of your equipment or inventory with the price icons on screen showed two badges on it (the F2 badge and its inventory icon, same price). The item's icon now waits for the F2 badge to go; the other icons stay.
- **Select item on an equipped item always saves it to your equipment again:** it no longer needs an inventory calibration (the default layout the price icons use is enough; calibrating only refines it), and after a new login, before exiled knows who plays, the item goes to the character you played last (or your only one). Only with several characters and none chosen before does it wait (up to 10 minutes, with its price) until a character is picked or confirmed by the game log, and it is saved then. It is saved only while exiled knows the inventory is open, or when the press itself copied the item right from an equipment slot, so an item on the ground where the closed inventory would be is never saved as gear.
- **No more "off the grid" on the belt, a ring or the gloves:** a Select item press a few pixels outside where exiled draws an equipment slot (between the ring and the gloves, under the belt) now counts for the slot next to it that the item fits.
- **Answering "Which character?" keeps your inventory icons:** the items you priced while exiled did not know the character yet are now that character's, instead of disappearing (and their equipped items are saved to it).
- **One guide prompt at a time:** two guide checks running at the same moment could both show the same prompt, so ✓ or ✕ on the visible pill could act on the wrong one. They now run one after the other.
- **Inventory price icons no longer show with the inventory closed:** after a click on the game world with the inventory open (walking, a stash, a vendor), the game keeps the inventory open but the icons hid, so the next inventory key, which closes it in the game, drew the icons over the game and every later press stayed inverted. That key now counts as the close it is, and an icon drawn while the inventory was closing is taken off at once.
- **Inventory icons drawn once per change:** the icons were redrawn twice in the same moment (the badge fading, then the price) and each draw wrote an info line to the log; an unchanged set is no longer redrawn and the line is debug only.
- **Toasts are no longer cut off:** a hotkey toast in a longer language (Russian, Spanish, Portuguese) was cut with "…" in its small one-line window; the words now wrap in a larger box near the cursor.
- **The guide window and "Which character?" are never cut:** shown before their size was known, they opened at an old, smaller size; they now start at the size they are drawn.
- **Select item never reuses an older copied item:** when its copy did not change the clipboard (an empty slot, the game ignoring the copy), the item copied before was priced, saved to the equipment slot under the cursor and drawn there. Only this press's own copy is used now; otherwise it says no item was found.
- **F2 over your gear no longer runs into the trade rate limit:** the same item pressed again within 10 minutes shows its price with its age ("2 min ago") with no request (within 2 minutes for "no listings" or an error; two presses at once share one search), and a press behind the trade site's rate limit waits its turn and says "Waiting for the trade rate limit: N s" (on the F2 badge too) instead of failing. Every press still shows the price.
- **League list:** concurrent lookups share one request, a failing league list backs off (up to 30 minutes) instead of being asked on every lookup, and the two price sites are asked at the same time.
- **Price search with no recognized mod:** when none of an item's lines match a trade stat, the editable search (base type) still opens, so you can pick the filters yourself, instead of a dead end.
- **A build of another league is never shown:** a character of the same name in another league no longer shows the imported build, the guide marks or the build cost of the other one. Build guide marks are now saved per character and league (marks saved before are kept for the character in play).
- **Settings saves in a row:** quickly changing two settings no longer lets the older save overwrite the newer one.
- **The consent screen keeps the keyboard:** Tab stays inside it, and the overlay behind it can no longer be reached.
- **Translated messages:** build cost and craft errors, and the craft money lines, now follow the overlay language.
- **Inventory icons:** an inventory with no priced item now hides the icons left from before; after the inventory key changes, the key alone no longer toggles the icons the wrong way until exiled sees the panel close. A bag item's icon now goes with its F2 badge however the badge goes (its timer, a click on it, the overlay opening).
- **The F2 badge no longer makes the overlay take the focus** when it was opened without it.
- **Consent text says exactly what is sent:** pseudonymous data (a random install ID, plus a random ID per character for Gameplay), never names, chat or what you type, and for each kind the exact list of what it sends, in all seven languages.
- **Texts:** the trade note in Settings points to Settings › Hotkeys; the guide reminders and map notes are translated to every overlay language; the Settings tabs fit in every language (Russian included) without cutting words.

## [1.0.1] - 2026-12-12

Fixes and polish for the Path of Exile 2 1.0 league.

### Added

- **The character comes back on its own after a login:** when the first zone of a login is the last zone of the character you played before, exiled picks that character again. Otherwise the mini HUD asks "Which character?" ("Qual personagem?" in Portuguese) with the league's saved characters, a new character and a dismiss. It never takes the game's focus, and the guide waits for your answer.
- The design rules for every screen (`DESIGN.md`), checked automatically on each change.

### Changed

- **F2 always opens the item view:** the "Open the craft guide" option of the hotkey is gone; Craft is one click away from the item view. Older settings load as before.
- **Every screen follows the v2 design** (Character, Price, Craft, Guide, Wealth, Settings, the assistant, the loot filter and the in-game windows): one text scale, the same buttons, chips and icons everywhere, and a more compact mini HUD over the game.

### Fixed

- **F10 with the inventory open** draws the equipped values again right away, with "Values: on/off" over them, instead of leaving the panel empty for a few seconds or until it was reopened.
- **The active guide survives a restart, an update and a reinstall:** the in-game guide window comes back for the zone you are in, with your marks, without waiting for a new zone or F7.
- **Craft has real data for Conquerors of Wraeclast** (game patch 1.0.0.2.4); the 1.0.0 release could not publish its crafting data.

## [1.0.0] - 2026-12-12

exiled 1.0, for the Path of Exile 2 1.0 launch.

### Changed

- **New default hotkeys:** F2 selects the item under the mouse (exiled copies it for you with a single Ctrl+C, only when you press the key and Path of Exile 2 is in front), F3 shows or hides the overlay and F4 toggles click-through. They replace Alt+D and Alt+Shift+T. Every hotkey can be changed in Settings, which warns about keys the game uses.
- **Redesigned overlay with five tabs:** Character (Summary, Build, Gear and Upgrades), Price, Guide, Wealth and Settings. A character strip under the header shows who you are playing, with level, ascendancy, league and a "Switch character" button. Craft opens from Gear, Upgrades and Price, and the assistant from the header. Larger text, one main button per screen, and the dark and gold look of the site.
- **Everything belongs to a character:** build, gear, upgrades, guide progress and wealth are kept per character and only shown with a character picked; a new character starts empty instead of showing another one's build. **Saved builds** lets a character use a build saved for another. The build saved by older versions is kept, not linked to any character, and offered first.
- exiled starts with Windows, quietly in the tray (can be turned off in Settings). The overlay, the launcher button and the hotkeys only appear while Path of Exile 2 is running, and hide while the game is minimized.
- The overlay window can be resized and moved and remembers where you left it; a UI scale (90 to 150 %) is in Settings. A small launcher button on top of the game shows or hides the overlay.
- Prices always come from the league selected in Settings (blank = the current league, which follows the trade site on launch day); an ended league goes back to the current one.
- Currency, stackables and uniques: stackable items are priced from poe.ninja, with poe2scout as the labelled estimate; a thin "current" price no longer beats the week's traded price, and the price view labels per-unit and stack prices. Uniques are priced by their rolls on the trade site, with editable filters. You can pin your own price per league.
- Build cost: each tier (budget, recommended, ideal) shows only its own trustworthy prices, with "≥" and "+N without price" when slots are missing; doubtful prices are marked "?" and left out of the total. The last result is saved and can be resumed with "Price missing only".
- Wealth is kept per league and shows only the selected league; the league's total is the big number at the top, with an Exalted ⇄ Divine toggle; League and Character views.
- exiled moves to **exiledoverlay.com** (site, updates and data). The old addresses keep working, so versions already installed keep updating.

### Added

- **F2 is the magic key:** the item view knows the kind of item (gear, flask, charm, jewel, currency, omen, rune, gem, waystone, tablet and more) and shows only its actions: compare with your slot, use as your current item, set as the build's target for a slot, add a gem to the build, or what a rune or omen does. By default F2 shows a small badge at the cursor (better, equal or worse than your slot, and the price) and the full overlay opens on click or F3; "F2 opens" in Settings switches to the full overlay.
- **Mini HUD** over the game that never takes focus: the F2 badge, short toasts for the hotkeys, and icons on the inventory cells of items you checked.
- **Game log (Client.txt)**, off by default: level and zone, your character named by itself (level-ups of a character it knows, the zone you log back in to, or a one-time "Is this you?"), the passive tree kept up to date from the allocated and refunded passives, and deaths of the playing character for telemetry, when allowed.
- **Guide tab** with the 1.0 campaign (Acts 1 to 6) and maps: where you are, every highlight of each zone, to-dos you can check off (or that the log checks off, including the real 1.0 boss lines and act-end bosses), and per-character marks shared with the in-game guide pill. A zone guide pill over the game (F7 shows or hides it) can be moved and switched to a vertical panel. Build levelling steps: passives in a connected order, gems and "Gear for level N" with a one-click trade search.
- **Capture gear:** a guided walk over the character's slots: open the character panel (C), hover each item and press F2. Only equipped items are saved, per character, and become the "current" gear next to the build: compare, price the current gear and see the gap to the build. F10 toggles the equipped values view.
- **Upgrades:** compare an item with your slot and get every way to improve each slot ranked by gain per divine, plus a whole-build plan for a budget that mixes buying and crafting.
- **Craft:** choose what to craft from the last checked item, a slot of your build or a custom item (class, base, item level, mods with tiers, fractured or desecrated mods, runes, or "at least N of a set of mods"); the planner searches every strategy in the league's data and shows the best policy as a diagram with p50, p90 and its cost, compared with buying. Flasks, charms, waystones and tablets can be crafted; impossible targets say why.
- **Assistant** (bring your own Anthropic key, stored in the Windows Credential Manager): ask about the last checked item, upgrades, craft plans, build cost and the guide. Trade searches and sharing level and zone are opt-in.
- **Loot filter:** builds exiled blocks from your build and prices and saves a new `.filter` file in your filter folder only through the save dialog, optionally on top of NeverSink's filter.
- **Vendor search:** a search string for vendor windows from your build ("Upgrades for my build", "Good crafting bases"), with a copy button, and an opt-in F6 hotkey that types it into the vendor search box.
- **Build:** copy the Path of Building code and export the build as a `.build` file for the in-game Build Planner, saved only through the save dialog.
- Item text from game clients in Portuguese, Spanish, Russian, Japanese, Korean and Chinese is read; the overlay itself speaks English, Portuguese (Brazil), Spanish, Russian, Chinese (Simplified), Japanese and Korean.
- Game icons for items and currencies in prices, Wealth, Build cost, Upgrades and Craft.
- **Undo** after removing or editing something (build, Wealth snapshot, inventory memory, character, build changes): a toast with "Undo"; nothing is deleted until it goes away.
- Opt-in telemetry, one switch per kind of data (crafting, app usage, gameplay from the game log), all off by default, with a local "View sent data" list and deletion by installation id.
- App log file (tray: "Open log folder"), including the hotkey presses and bindings, to help with bug reports.
- Support link, and the MIT license and third-party notices shipped with the installer.

### Fixed

- Trade searches read the 1.0 trade site's answers (mods as objects), list the shield classes of 1.0 and never write "Shields" into a filter.
- Magic items are searched by their base type and rarity, and an old search never overwrites a newer one.
- A failed download that raced a league change is not remembered, and prices from another league are never shown.
- Number fields accept a decimal point or comma in any language.

## [0.2.0] - 2026-11-29

### Added

- Edit the trade search: open "Edit search" under a trade price to turn each mod on or off and set its min and max, and to add item level, quality and corrupted filters. Click "Search again" to price the edited search, or "Reset" to go back to the item's values. A new search only runs when you click, through the same rate limit as Alt+D; while the trade site asks you to wait, the button counts down.
- "Check for updates" in the tray menu: shows the overlay and checks for a new version right away. The banner says whether an update is available, exiled is up to date, or the check failed.

## [0.1.0] - 2026-11-29

First release.

### Added

- Price check overlay for Path of Exile 2 on Windows: copy an item in game with Ctrl+C, press Alt+D, and the overlay shows the item and its price. Currency and uniques are priced with poe2scout.
- Optional pricing of normal, magic and rare items with the trade site's unofficial API, rate-limited and off by default.
- Settings (gear button or tray menu): trade pricing on or off, and the value range used in trade searches (1 to 50 %, default 10).
- Alt+Shift+T toggles click-through, so clicks pass through the overlay to the game.
- Tray icon with Show overlay, Settings and Quit.
- A hotkey already taken by another app no longer stops exiled: it keeps running and the tray and the overlay say which key is unavailable.
- Automatic updates: exiled checks for a new version at startup and on "Check for updates", and installs it only after you click "Install and restart".
- Installation guide.
