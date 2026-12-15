# 0016. Game log and the automatic price check on by default

- Status: accepted
- Date: 2026-12-13
- Supersedes: the "off by default" point of [ADR 0002](0002-trade-api-optional.md) (the rest of it stands: optional, isolated, rate-limited, a setting that turns every trade call off)

## Context

In the 1.0.2 test, Denilson asked that every F2 press over an item price it automatically, whatever the item (currency, uniques, gear, rares), without another click, and that **Read game log** be on by default. Until 1.0.1 three settings were off by default: `log_enabled`, `hotkey_check_price` (price on the press) and `trade_enabled` (trade-site pricing of normal, magic, rare and unique gear). The settings file writes every field, so a file from before 1.0.2 cannot tell a setting the player never touched from one turned off.

## Decision

1. **New installs:** `log_enabled`, `hotkey_check_price` and `trade_enabled` default to on.
2. **Updates:** `settings.json` gets `defaults_version` (missing = 0). A file below version 1 has those three settings turned on once when loaded and is written back with version 1 at once; nothing else in the file changes. From then on the player's choice stands (every save from the UI writes the current version).
3. **Still optional:** each stays a setting the player turns off in Settings (the price check under Hotkeys, trade pricing under Privacy, the log under In game), with text saying what it does. The trade rules of ADR 0002 stand: one search and one fetch per press, the client's rate limits and backoff, the selected league, no price server, no session cookie or credentials. The game-log rules stand: read-only, shared access, never copied, nothing from it leaves the machine (only the player's own character name is kept locally; no chat and no other player's name is logged or stored).
4. Telemetry stays off until the player accepts its terms; the game log being on sends nothing.

## Consequences

- An updated install that had turned one of these off gets it on again once, after the update; the CHANGELOG and the release notes say so.
- More trade searches by default: still one per press, within the site's rate limits.
