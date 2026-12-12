# 0015. Inventory icons: closed by the X, a click off the panel, Space and a zone change

- Status: accepted
- Date: 2026-12-11
- Supersedes: the "Space not observed" point of [ADR 0014](0014-inventory-icons-chat-not-space.md) (the rest of it stands)
- Extends: [ADR 0012](0012-passive-inventory-key.md) (the passive inventory key)

## Context

In test 24, on Path of Exile 2 1.0, Denilson closed the inventory with the panel's close button (X) and exiled's icons (the eye) stayed over the game. The panel model only closed on the inventory key and Escape; a click on the X is a mouse click exiled did not observe, and the cursor rule (4 s away from the panel) does not fire because the X is on the panel. He asked for the X, a click off the panel, Space (the game's "close all panels" in 1.0), the game leaving the foreground or minimizing, and a zone change to hide the icons (change `inventory-close-x`).

## Decision

1. **A passive low-level mouse hook (`WH_MOUSE_LL`) only while the panel is believed open with the game in front.** It is installed and removed on the key hook's thread as the panel opens and closes; it always calls `CallNextHookEx` and never swallows an event; only the screen position of a real (not injected) left button press leaves it. No movement, no other button, nothing stored, nothing logged but the decision.
2. **Where the click landed is pure geometry** (`domain::inventory::Grid::click_at`): the close button (the right end of the panel's header, relative to the grid, scaled and moved by the calibration like the slots) closes the panel; anywhere else on the panel (items, slots, frame, header) keeps it open; off the panel (the game world, the stash, a vendor, another panel) closes it; off the game's client area or on one of exiled's own windows, nothing.
3. **Space is observed again, only while the panel is believed open**, as the game's "close all panels"; in a chat line it is a letter and changes nothing.
4. **A zone change in the game log** (entering an area, or going back to the character selection) closes the panel.
5. The rest of ADRs 0012 and 0014 stands, including the foreground rule (leaving the game or minimizing it hides the icons; they come back with the game, which keeps the panel open).

## Consequences

- A click off the panel with the panel still open (walking with the inventory open, clicking a stash or a vendor) hides the icons and the model believes the panel closed: the next inventory key press is taken as an open while the game closes it. That press can show the icons over a closed panel until the next click off the panel, Escape, Space or 4 s with the cursor away. Accepted: the icons are hidden in the common "moved on" case, and every close path the game offers is now observed.
- A Space dodge with the panel open (if the game dodges instead of closing panels) hides the icons the same way.
- The close button's place is an estimate, like the rest of the layout, until confirmed in game (`docs/launch-day.md`); its rectangle is the whole right end of the header so a near miss still counts.
- exiled observes left clicks while the inventory is open. CLAUDE.md, the README and `docs/install.md` say so.
