# 0014. Inventory icons: Enter observed for the chat, Space not observed

- Status: accepted
- Date: 2026-12-01
- Supersedes: [ADR 0013](0013-inventory-icons-follow-the-panel.md)
- Extends: [ADR 0012](0012-passive-inventory-key.md) (the passive inventory key)

## Context

ADR 0013 made the inventory icons follow the panel and observed Space as the game's "close all panels". In Path of Exile 2 Space is the default dodge roll, not a panel key: every roll would have closed the panel in exiled's model. The review of the change `inventory-icons-follow-panel` also found that the chat was ignored: typing "trade bob" with the panel open flipped the state on each plain "b", so it ended up inverted.

## Decision

1. **The hook observes the inventory key, Escape and Enter**, never Space. Passive as before: always `CallNextHookEx`, only the first key-down, never injected keys, with whether Ctrl, Alt, Shift or a Windows key was held; never logged or stored. No other key leaves the hook procedure.
2. **The chat, passively** (`domain::inventory::Panel`): Enter opens the chat, Enter (send) or Escape closes it. While a chat line is typed, the inventory key is a letter and changes nothing, and Escape closes only the chat. Alt+Enter (the game's fullscreen toggle) is not the chat. A chat closed unseen (a click on the game world) is believed closed after 20 s.
3. **The rest of ADR 0013 stands**: the inventory key alone opens or closes the panel; Escape closes it; the game leaving the foreground hides the icons and its return shows them; the cursor away from the panel 4 s hides them until it returns; a read-only poll (cursor position, foreground window) while the panel is open; only the icons take clicks, through a non-activating window; a click opens the stored result without a new lookup; equipped slots by geometry relative to the grid.
4. **No focus taken on a click.** The overlay opened from an icon (or the badge, or a hotkey) is shown without activation (made not focusable for the show, `overlay::show_without_focus`); it takes the focus only when the player clicks inside it.

## Consequences

- exiled observes the inventory key, Escape and Enter. CLAUDE.md, the README and `docs/install.md` say so.
- Other panels and "close all panels" open or close on keys exiled does not observe: the cursor and foreground rules bound an icon left over a closed panel to while the cursor is over where the panel was, and the next Escape puts the model in step again.
- A chat sent with the mouse or closed by a click leaves the inventory key ignored for up to 20 s.
