# 0012. Inventory icons: the inventory key is observed passively, never taken or sent

- Status: accepted
- Date: 2026-12-01
- Extends: [ADR 0007](0007-one-key-price-check.md) and [ADR 0010](0010-vendor-search-hotkey.md) (the only input exiled sends to the game)

## Context

Denilson approved for 1.0 (2026-12-01, change `mini-hud`, part C) that the mini HUD shows the arrow (↑ = ↓) and a short price on the inventory cells of the items the player pressed Select item on, when the player opens the inventory, modelled on poe2mt (which registers items as the player copies them and never automates input). To know when the inventory opens, exiled must notice the game's inventory key (`I` by default). A global hotkey registration would take the key from the game, so the inventory would no longer open.

## Decision

1. **A passive low-level keyboard hook** (`WH_KEYBOARD_LL`, `src-tauri/src/inventory.rs`). The procedure always calls `CallNextHookEx` and never returns a non-zero value: every key reaches the game unchanged. It forwards, through a non-blocking channel, only the inventory key and Escape, only their first key-down (not the auto-repeat), never injected keys. No other key leaves the procedure; no key is logged or stored.
2. **Only while it matters:** the hook is installed only while Path of Exile 2 runs (`lifecycle::in_game`) and the **Inventory icons** setting is on (on by default), and uninstalled when either stops. A forwarded key does something only with the game as the foreground window.
3. **Nothing is sent and nothing is read from the game.** The cell of an item comes from the cursor position at the player's own Select item press (the one Ctrl+C of ADR 0007), the game window's client area (`GetClientRect`) and the inventory layout (`domain::inventory`, pure and tested). No hover, scan, screen or memory read, no extra clipboard read. A one-time calibration (two clicks on exiled's own window over the game) replaces the layout for a UI scale it does not match.
4. Remembered items live in memory, per league and character, and are forgotten when the game closes or on **Clear**.

## Consequences

- exiled observes one more key than its hotkeys. CLAUDE.md, the README and `docs/install.md` say exactly what is observed. Any key that would be taken, blocked or sent needs a new ADR.
- The default layout is measured from Path of Exile 1's 1080p inventory and must be confirmed in Path of Exile 2 (`docs/launch-day.md`); the calibration covers the rest.
- The inventory key also types in the chat; the icons may then show for 30 s. Accepted.
