# Install exiled

exiled runs on Windows 10 and 11, next to Path of Exile 2.

> **exiled is not affiliated with or endorsed by Grinding Gear Games.**

## 1. Download the installer

Download the latest release, 0.1.0: [`exiled_0.1.0_x64-setup.exe`](https://exiled.denilsonlehner.com/updates/exiled_0.1.0_x64-setup.exe).

You only download it once: after installing, exiled updates itself (see [Updates](#updates)). The current version is always listed in [`latest.json`](https://exiled.denilsonlehner.com/updates/latest.json) (`platforms.windows-x86_64.url`).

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

Start exiled from the Start menu. Nothing appears: the overlay starts hidden and has no taskbar button.

| Key | What it does |
| --- | --- |
| Ctrl+C (in game, over an item) | The game copies the item text to the clipboard. You press this yourself. |
| Alt+D | exiled reads the clipboard once and shows the item and its price. |
| Alt+Shift+T | Toggles click-through, so mouse clicks pass through the overlay to the game. |
| Esc or × | Hides the overlay. |

Currency and uniques are priced with [poe2scout](https://poe2scout.com). Normal, magic and rare items are priced only if you turn on the trade site in the settings.

### Edit the trade search

For a normal, magic or rare item priced with the trade site, **Edit search** under the price lists the filters the search used: the pseudo totals (resistances, life, mana, attributes) and the other matched mods, each with a checkbox and min/max values prefilled with the item's value ± the range from the settings. **Item level**, **Quality** and **Corrupted** are there too, off by default and prefilled with the item's values.

Untick a mod to leave it out, change or clear a min or max (empty = no limit), then click **Search again**: the price, the listing count and the cheapest–most expensive range update, marked "edited search". **Reset** puts back the item's values. Nothing is searched while you type; each click is one search, under the same rate limit as Alt+D (the button shows the wait when the limit is reached; [ADR 0005](adr/0005-trade-search-again-on-click.md)).

Editing needs the overlay to take clicks: if click-through is on, press Alt+Shift+T first. Clicking an input gives the overlay keyboard focus; click the game to go back to it. Alt+D never takes focus from the game.

### Build and build cost

Click **Build** in the overlay header. In Path of Building (PoE 2), open **Import/Export Build** and copy the build code, then paste it in the box (Ctrl+V) and click **Import**. Paste the code itself: links such as pobb.in or poe.ninja are not opened. exiled shows the class, ascendancy and level, the main skill, the skill groups and the items per slot. The code is saved to `%APPDATA%\com.delehner.exiled\build.json` and loaded again next time; **Change build** replaces it, **Remove** deletes it. A new Alt+D price check switches back to the price view; click **Build** to return.

**Price this build** prices every equipped item (a weapon also used as the swap weapon counts once):

- Uniques: poe2scout, the same price in every tier.
- Normal, magic and rare items: the trade site, only if it is on in the settings (otherwise they show "off" and only uniques are priced). Each tier is one trade search by the item's mods; its price is the median of the 10 cheapest listings. Every bound is a minimum, so better rolls also count:
  - **Budget**: only the main mods (pseudo totals for resistances, life, mana and attributes, then explicit mods), at most 3, each at 70% of the build item's value. Implicit, rune and enchant mods are not searched on their own, but the pseudo totals still count implicit and rune lines.
  - **Recommended**: every matched mod at 90% of the item's value.
  - **Ideal**: every matched mod at 110% of the item's value.
  - Weapons are searched by their exact base type. A magic weapon or off-hand whose type exiled can't tell from its name is not priced (its name carries the affixes).

The table shows each slot's three prices and the totals (in divines above one divine); a "+N?" next to a total counts slots without a price (hover a cell for the reason). Searches run one at a time within the trade site's rate limit, so a build can take a few minutes: the overlay shows which slot it is searching and how long it waits. **Cancel** stops before the next search. Results are reused for 30 minutes, so **Price again** after a cancel only searches what is missing. If the trade site refuses a search (rate limit, error), the run stops and the rest stays "…"; try again later ([ADR 0006](adr/0006-build-cost-searches-on-click.md)). Jewels socketed in the passive tree are not priced yet.

**Why two keys?** exiled never sends keys to the game, per the GGG third-party policy ([ADR 0001](adr/0001-first-architecture-decisions.md)). You copy the item, exiled reads the copy.

exiled puts an icon in the system tray (notification area; it may be under the ^ overflow arrow). Left-click it to show the overlay; right-click for **Show overlay**, **Settings**, **Check for updates**, **Open log folder** and **Quit**.

### Settings

The gear button (⚙) in the overlay, or **Settings** in the tray menu, opens the settings:

- **Price rares with the trade site**: off by default. Uses the Path of Exile 2 trade site's unofficial API, which is rate-limited. Searches only happen when you press Alt+D or click **Search again** or **Price this build**; the stat list is downloaded once when you turn it on ([ADR 0002](adr/0002-trade-api-optional.md)).
- **Value range ±%**: how far each mod value can vary in the trade search (1 to 50, default 10).
- **League**: the league prices come from. Leave it empty (default) to follow poe2scout's current league: when a new league starts, exiled switches by itself within about 10 minutes of poe2scout listing it, without a restart. In the first hours of a league, before poe2scout lists it, type the league's name as the trade site shows it (suggestions come from poe2scout): rare prices from the trade site use it right away, currency and unique prices come back once poe2scout has them. Clear the field afterwards.
- **Read game log (Client.txt)**: off by default. See [Game log](#game-log).
- **Client.txt path**: the path to `Client.txt`, used when the game log is on. Leave it empty to look in the default folders.

Settings are saved to `%APPDATA%\com.delehner.exiled\settings.json`.

### Game log

With **Read game log (Client.txt)** on, the overlay shows a small line under the header with your character's level and class, the current zone and its area level, e.g. "Level 12 Monk · Clearfell (area level 8)".

What exiled does with the log:

- It reads the game's own log file, `Client.txt`, once a second while the setting is on. Turn it off and reading stops.
- It only reads: the file is opened with shared read access, never locked, written or truncated, so the game keeps writing it as usual. Reading the log never makes exiled do anything in the game.
- It only uses level-up, zone and area-level lines; everything else in the file is skipped. At start it reads the last 512 KiB to find where you are; it never goes through the whole history.
- Nothing read from the log leaves your machine.

Where it looks when **Client.txt path** is empty:

| Install | `Client.txt` |
| --- | --- |
| Steam | `C:\Program Files (x86)\Steam\steamapps\common\Path of Exile 2\logs\Client.txt`, plus the same folder in every other Steam library (from Steam's `steamapps\libraryfolders.vdf`) |
| Standalone (GGG installer) | `C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\logs\Client.txt` or `C:\Program Files\Grinding Gear Games\Path of Exile 2\logs\Client.txt` |

For any other folder, paste the full path in **Client.txt path**.

Limits: only the English game client's messages are recognised. The log has no character id, so a party member's level up would show too. The line formats come from community tools and have not been checked against every patch yet.

### Updates

Released versions update themselves, with your consent ([ADR 0003](adr/0003-auto-update.md)). exiled checks `https://exiled.denilsonlehner.com/updates/latest.json` at startup and when you click **Check for updates** in the settings or in the tray menu. When a newer version exists, a small banner offers **Install and restart**; nothing is downloaded until you click it. The installer runs with a progress bar and reopens exiled. Dismiss the banner (×) to keep the current version for now. Test builds from CI check too, and offer the latest release when it is newer than the build.

### Quit

Right-click the exiled tray icon → **Quit**.

## Uninstall

Windows Settings → **Apps** → **Installed apps** → exiled → **Uninstall**, or run the uninstaller in the install folder. To remove your settings and logs too, delete `%APPDATA%\com.delehner.exiled` and `%LOCALAPPDATA%\com.delehner.exiled`.

## Troubleshooting

| Problem | Fix |
| --- | --- |
| Alt+D or Alt+Shift+T does nothing | Another app already uses that key. exiled keeps running without it: the tray menu shows e.g. "Alt+D unavailable (used by another app)", the tray tooltip lists it, and the overlay shows a warning (open it from the tray; you can dismiss it with ×). Close or rebind the other app, then quit exiled from the tray and start it again. |
| The overlay does not show over the game | Switch the game to Windowed Fullscreen or Windowed. |
| "The clipboard does not hold a Path of Exile item" | Hover the item in game and press Ctrl+C before Alt+D. |
| "trade rate limit reached; try again in Ns" | The trade site limits how often you can search. Wait the shown number of seconds. |
| "poe2scout has no prices for the league … yet" | Normal in the first hours of a league. Try again later; once poe2scout lists the league, clear **League** in the settings. |
| "the current league is unknown …" | poe2scout is down or marks no league as current yet. Type the league in **League** in the settings. |
| "poe2scout is unavailable right now (…)" | poe2scout is down or slow. Currency and unique prices come back by themselves; rare prices from the trade site still work. |
| "the trade site is unavailable right now (…)" | The trade site is down, in maintenance or overloaded (common at a league start). Try again in a few minutes. |
| "the trade site does not know the league …" | The league name differs on the trade site, or the league has not opened yet. Type the league as the trade site shows it in **League** in the settings. |
| "…priced with the trade site, which is off" for a rare | Turn on **Price rares with the trade site** in the settings. |
| "Game log not found" | The game is not in a default folder. Set **Client.txt path** in the settings to the full path of `logs\Client.txt` in the game folder. |
| "Waiting for the game log" | The file does not exist yet at that path: start the game once, or fix the path. |
| Wrong level or class shown | At start exiled reads the end of the log, so until your character levels up it can show the last level-up from a previous session, possibly of another character. Switching characters writes no line to the log; the next level-up corrects it. |
| Level or zone stays "?" | Nothing was logged yet since exiled started reading: change zone or level up. A client in another language is not supported. |

### Log file

exiled writes what goes wrong (a hotkey taken by another app, an invalid settings file, a failed price lookup or update check, a crash) to `%LOCALAPPDATA%\com.delehner.exiled\logs\exiled.log`. Right-click the tray icon → **Open log folder** to open it. The file is capped at 1 MB; when it fills up it becomes `exiled.log.1` (replacing the older one) and a new `exiled.log` starts, so the logs never take more than about 2 MB. Times are in UTC.

If exiled crashes, the log keeps one `ERROR panic:` line with the exiled version, the Windows version, where in the code it happened and the error message, with any quoted text removed. The first line of each session has the exiled and Windows versions too.

The log never holds clipboard text that is not an item, nor keys or tokens. Attach `exiled.log` (and `exiled.log.1`, if there is one) when you report a problem.

For more detail, set the environment variable `EXILED_LOG` to `debug` (for example `setx EXILED_LOG debug` in a terminal), then quit exiled from the tray and start it again. Remove the variable (or set it to `info`) to go back to the default. Other values: `warn`, `error`, `trace`, `off`.
