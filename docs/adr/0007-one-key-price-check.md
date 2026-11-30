# 0007. One-key price check: exiled sends one Ctrl+C; configurable hotkeys

- Status: accepted
- Date: 2026-11-30
- Supersedes: decision 2 of [ADR 0001](0001-first-architecture-decisions.md) (item capture without synthetic input)

## Context

ADR 0001 kept item capture to two key presses: the player presses Ctrl+C in game, then the overlay hotkey (Alt+D), which reads the clipboard once. Denilson decided (2026-11-30) that this is too slow and that Alt+D clashes with game keys: he wants a hotkey that prices the item under the mouse in one press, like PoE Overlay, Awakened PoE Trade and Exiled Exchange 2, which send a single Ctrl+C to the game themselves when the player presses their hotkey, plus a hotkey that only shows or hides the overlay.

GGG's rules, quoted in [`docs/research/policies-and-data-sources.md`](../research/policies-and-data-sources.md#1-ggg-third-party-policy-reading-clienttxt):

- Overlay rules: "Reading from the screen or clipboard may only be performed once per manual key press."
- Macro rules, which govern input sent to the game: "Macros must be invoked manually by the user" (not by "timers, reacting to file changes" or reading the screen); "Each macro invocation must have one set function (it cannot cycle between actions)"; "The resulting function may only perform one action that interacts with the game".

Copying an item is a client-side action (the game puts text on the clipboard; nothing goes to the server), so one Ctrl+C on a manual key press is one set function with one game action, the same as the player pressing Ctrl+C.

Path of Exile 2's default key bindings (the `[ACTION_KEYS]` section of `poe2_production_Config.ini`, as written by the game) were checked for the new defaults: D alone is "detonate", Alt is "highlight" (held), Shift is "attack in place" (held), Ctrl is "toggle skill bar" (held, second skill bar on Ctrl+Q/W/E/R/T), Ctrl+U opens the atlas passive tree, Space is dodge roll; Y has no binding, and Ctrl+D and Ctrl+Shift+D have none.

## Decision

1. **One Ctrl+C on a manual key press.** When the player presses the price-check hotkey, **Copy the item for me** is on and the foreground window is the Path of Exile 2 client (title exactly "Path of Exile 2", and window class `POEWindowClass` or an executable named `PathOfExile*.exe`, so a folder or shortcut titled like the game does not count), exiled sends exactly one Ctrl+C to the game, in one `SendInput` batch. If the player is holding Ctrl (a Ctrl+... hotkey), no Ctrl is injected: a key-up for each Shift or Alt still held from the hotkey, then C down, C up. Otherwise: Ctrl down, those key-ups, C down, C up, Ctrl up (Ctrl goes down first so releasing Alt does not open the window menu). The key-ups make the game see a clean Ctrl+C, not Ctrl+Shift+C or Ctrl+Alt+C; they are not undone (that would be more input), so Windows and the game treat that Shift or Alt as up until the player lets go of it. exiled then waits up to 500 ms for the clipboard to change (polling the clipboard sequence number, which does not read the content) and reads the clipboard once. If the clipboard does not change, it is read as it is, as in the two-key flow.
2. **Nothing else, ever.** No repetition and no retry of the Ctrl+C, no timers or other triggers, no other keys (no Ctrl+Alt+C advanced copy), no clicks, no cursor movement. A key press that arrives while the previous capture is still running is dropped. The Ctrl+C is never sent when the game is not the foreground window; the hotkey then reads the clipboard only.
3. **The setting is on by default** and says what it does; after an update or a first install, the overlay shows once that it is on, until the player dismisses it. Off, the hotkey only reads the clipboard (the ADR 0001 behaviour). Windows only; on other systems the hotkey reads the clipboard only.
4. **Configurable hotkeys.** Price check, show/hide overlay and click-through are set in the settings by pressing the keys, saved in `settings.json` (`hotkeys`; `null` = off) and registered one by one, so a key owned by another app never stops the others or the app (reported in the tray and the overlay, as before). Files from earlier versions get the defaults; an unusable hotkey in the file falls back to its default, or off when another hotkey has that default. While the settings record a key, the hotkeys are unregistered so pressing the current one records it.
5. **Defaults:** price check **Ctrl+D** (the community price-check key in Awakened PoE Trade and Exiled Exchange 2; unbound in the game), show/hide overlay **Ctrl+Shift+D** (next to it; unbound), click-through **Ctrl+Shift+Y** (Y is unbound in the game). Alt+D and Alt+Shift+T are no longer defaults: holding Alt (highlight) or Shift (attack in place) while pressing D (detonate) or T (a skill) would reach exiled instead of the game.
6. **Checks on hotkeys.** Refused: keys without Ctrl or Alt (they would fire while typing in chat; F1–F12 are the exception), the Windows key, Tab, Enter, Esc and arrows, any Ctrl+C combination (the key exiled sends; Ctrl+Alt+C is the game's advanced copy), C with any modifier for the price check (the player would be holding the key exiled presses), Ctrl+V/X/A/Z/F, Alt+F4, Alt+Space, Ctrl+Alt+Delete, and duplicates (the hotkey being changed is the one refused). Allowed with a warning: Path of Exile 2 default bindings (for example Ctrl+Q, Alt+D, F1) and Ctrl+Alt (AltGr on many layouts). The rules live in `crates/hotkey`, tested in CI.

## Consequences

- One key press per item. The two-key flow still works with the setting off, or with it on when the cursor is not over an item (the clipboard is read as it is).
- exiled now sends input to the game, which the CLAUDE.md non-negotiables forbade; they now allow exactly this Ctrl+C and nothing else. Any other synthetic input needs a new ADR.
- `SendInput` cannot reach a game running as administrator while exiled is not (Windows UIPI); the hotkey then reads the clipboard as it is, and the log says the Ctrl+C failed.
- The Ctrl+C reaches whatever control has focus in the game window; in the chat box it copies selected text instead of an item, which the parser then drops as "not an item".
- The game-key warnings come from the default bindings; a player who rebinds the game's keys may see a warning that no longer applies, or none for a key they bound. Reading the player's `poe2_production_Config.ini` would fix that and is left for later.
- Global hotkeys apply system-wide while exiled runs (Ctrl+D is "bookmark" in browsers, for example); the player can change or turn off any of them.
