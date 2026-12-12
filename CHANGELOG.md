# Changelog

All notable changes to exiled are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

The section of a release (`## [X.Y.Z] - YYYY-MM-DD`, up to the next `## ` heading) is the fallback for the update notes shown in the app when the release tag has no message ([`docs/release.md`](docs/release.md)). Keep it player-facing, and keep link reference definitions out of this file: they would end up in the notes of the last section.

## [Unreleased]

### Changed

- Each build now belongs to a character: the overlay loads the build of the character you play (named by the game log or picked by you) and a new character starts without one, instead of showing another character's build. **Saved builds** in the Build tab lets a character use a build saved for another. The build saved by older versions is kept, not linked to any character, and offered first.
- The overlay and the mini HUD take the look of the site: nearly square corners, tags in Cinzel caps, gold section rules with a diamond, and lighter marks inside the tags.
- Wealth: the league's total wealth is the big number at the top, with an Exalted ⇄ Divine toggle (converted at the selected league's rate, remembered); the chart, tiles and history follow the same unit.
- exiled moves to **exiledoverlay.com** (site, updates and data) and `api.exiledoverlay.com` (telemetry). The old addresses keep working, so versions already installed keep updating.

### Added

- The game log now names your character by itself: the level-ups of a character it knows (never a party member's), the zone you log back in to, or a one-time "Is this you?" for a new name. The character's record is saved on its own, and picking a known character or typing a name in the status line always saves it, even with an undo pending.

- **Undo** after removing the build, deleting a Wealth snapshot, clearing the inventory memory or forgetting a character: a toast with "Undo" for about 6 seconds; nothing is deleted until it goes away.
- **Capture gear** (Build tab): a guided walk over the character's slots. Open the character panel (C), hover each item and press the price-check hotkey; the items are saved per character and become the gear the Build, Upgrades and Craft tabs use. Each slot shows how old its capture is and can be captured again. Exiled cannot see the character panel, so nothing updates until you capture again; the passive tree still comes from your Path of Building code.
- A **Craft** tab: choose what to craft from the last price-checked item, a slot of your build, or a custom item you build by hand (class, base type, item level, mods with a tier each, optionally one fractured or desecrated), with the checks on what an item can hold. "Change item" goes back to the choice.

### Changed

- Craft: the best policy now has a diagram (the route it most often takes to the target, with the branches at each step) and its p50, p90 and cost chart. Plans that cost over 20 times the best are hidden behind a button, the "no price" note is said once, and the older-data notice shows a date instead of a technical error.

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
