# Changelog

All notable changes to exiled are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

The section of a release (`## [X.Y.Z] - YYYY-MM-DD`, up to the next `## ` heading) is the fallback for the update notes shown in the app when the release tag has no message ([`docs/release.md`](docs/release.md)). Keep it player-facing, and keep link reference definitions out of this file: they would end up in the notes of the last section.

## [Unreleased]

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
