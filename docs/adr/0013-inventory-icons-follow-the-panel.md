# 0013. Inventory icons follow the panel: Space observed too, clickable icons

- Status: superseded by [ADR 0014](0014-inventory-icons-chat-not-space.md)
- Date: 2026-12-01
- Extends: [ADR 0012](0012-passive-inventory-key.md) (the passive inventory key)

## Context

In test 20 Denilson reported three problems with the inventory icons (change `inventory-icons-follow-panel`): the icons stayed over the game world after he closed the inventory ("as vezes quando eu FECHO O INVENTARIO ELE FICA ALI FLUTUANDO TAMBEM"), the equipped items never showed an icon, and the icon could not be clicked ("não poder clicar no ícone do exiled novamente é péssimo"). The inventory key only toggled the icons, and only Escape and a 30 s timer hid them: closing the inventory with Space (the game's "close all panels"), with another panel or with alt-tab left them floating.

## Decision

1. **The hook also observes Space**, the game's "close all panels", exactly like Escape: passive, always `CallNextHookEx`, only the first key-down, never injected keys, never logged or stored. It forwards, with each of the three keys (inventory key, Escape, Space), whether Ctrl, Alt, Shift or a Windows key was held, so a modified press of the inventory key is not taken as an open. No other key leaves the hook procedure.
2. **What the panel is believed to be is a pure state machine** (`domain::inventory::Panel`): the inventory key pressed alone opens a closed panel and closes an open one; Escape and Space always close it; the game leaving the foreground (alt-tab, minimize) hides the icons and the return shows them again (the game keeps the panel open); the cursor away from the panel for 4 s hides them until it comes back. A Select item press never changes it.
3. **A read-only poll while the panel is believed open**: every 50 ms the cursor position, and every 250 ms which window is in front and the game's client area (`GetForegroundWindow`, `GetClientRect`). Nothing else is read; no hover, scan, screen capture or OCR; nothing is sent to the game.
4. **Only the icons take clicks.** The HUD window over the panel lets every click through to the game except over an icon: the page reports where it drew them, and the poll makes the window take clicks only while the cursor is on one. The window is not focusable (`WS_EX_NOACTIVATE`): a click never activates it, the game stays in front. A click opens that press's stored result in the overlay, without a new lookup.
5. **Equipped items** are remembered at their equipment slot, from the cursor at the player's own Select item press and the slot geometry relative to the grid (`domain::inventory::EquipSlot`, scaled by the calibration). Slots the Build view priced from the captured gear show that price, from memory.

## Consequences

- exiled observes one more key (Space) than ADR 0012. CLAUDE.md, the README and `docs/install.md` say so.
- Other panels (map, social, options...) open on keys exiled does not know: they are not observed, and the cursor and foreground rules bound an icon left over a closed panel to while the cursor is over where the panel was; the next Escape or Space puts it in step again.
- While the cursor is on an icon, a click there goes to exiled, not to the item under it. The icons are small and sit in the cell's corner.
- The equipment geometry is measured on one 2560×1440 capture and must be confirmed in game (`docs/launch-day.md`), like the grid's.
