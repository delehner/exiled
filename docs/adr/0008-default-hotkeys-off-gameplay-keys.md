# 0008. Default hotkeys off movement and skill keys

- Status: accepted
- Date: 2026-11-30
- Supersedes: decision 5 (defaults) of [ADR 0007](0007-one-key-price-check.md); the warnings part of its decision 6

## Context

ADR 0007 set the defaults to Ctrl+D (price check), Ctrl+Shift+D (show/hide overlay) and Ctrl+Shift+Y (click-through). Denilson (2026-11-30): "Evite a tecla D nos atalhos. Ela é utilizada pra movimentação e fica horrível no overlay. EVITE TECLAS QUE O USUÁRIO PODE UTILIZAR PRA MOVER, UTILIZAR MAGIAS, ETC." D is a WASD movement key; a global hotkey on Ctrl+D swallows D while the player holds Ctrl for the second skill bar and moves. He then added that the player must stay free to configure any hotkey: the rule is for the defaults.

The keys players move and cast with: the left-hand cluster (Q W E R T, A S D F G, Z X C V B), WASD and the arrow keys, the number row 1–5 (flasks and charms), Space (dodge roll), Tab (map) and \` (minion commands), plus every key Path of Exile 2 binds by default. From the `[ACTION_KEYS]` section of `poe2_production_Config.ini` (see ADR 0007): skills on the mouse buttons, Q W E R T and Ctrl+Q/W/E/R/T; flasks 1 and 2; temporary skills 6 and 7; panels B C G H I J K L M N O P U V /; D detonate, F pick up, X weapon swap, Z item labels, ' league panel; PageUp/PageDown zoom; F1 performance overlay and F8 screenshot. F2–F7 and F9–F12 have no binding. Awakened PoE Trade and Exiled Exchange 2 ship F5 (/hideout) and F9 (/exit) as chat commands, so players running them alongside exiled have those taken.

## Decision

1. **Defaults: F2 price check, F3 show/hide overlay, F4 click-through.** Single keys in the F row, unbound in Path of Exile 2, away from the movement and skill keys, distinct, one press each, and reachable by the left hand while the right hand keeps the mouse over the item. F5 and F9 stay free for the other tools' chat commands. A test keeps the defaults free of every warning below.
2. **Gameplay keys only warn.** A hotkey whose main key is a movement key (WASD, arrows, Space) or a skill, flask or panel key (the cluster above, Tab, \`, the default bindings), with any modifier, saves with a warning saying what the key does in the game. The player decides. Arrow keys and Tab become recordable for that reason.
3. **Refusals stay about safety and function only:** keys without Ctrl or Alt except F1–F12 (chat), the Windows key, Enter/Esc/Backspace, any Ctrl+C combination, C for the price check, Ctrl+V/X/A/Z/F, Alt+F4, Alt+Space, Alt+Tab, Ctrl+Alt+Delete, and duplicates (ADR 0007, decision 6, plus Alt+Tab now that Tab can be recorded).
4. **Migration.** `settings.json` gets `hotkey_defaults_version` (2; missing = 1). On load, each hotkey still on its exact ADR 0007 default moves to the new default, unless another hotkey already uses that new default; hotkeys the player changed are kept. Saving from the settings writes version 2, so a player who picks Ctrl+D again after the update keeps it.

## Consequences

- One key per action, nowhere near the hands' gameplay positions.
- F2, F3 and F4 are global while exiled runs: F2 renames in Explorer, F3 searches in browsers, F4 opens the address bar in Explorer. The player can change or turn off any of them.
- Players who already use F2–F4 for something else (another overlay, a streaming tool) see the "unavailable" warning and pick other keys.
- Warnings use the game's default bindings; a player who rebound the game may see warnings that no longer apply.
