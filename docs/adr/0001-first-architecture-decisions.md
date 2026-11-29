# 0001. First architecture decisions

- Status: accepted
- Date: 2026-11-29

## Context

Starting the overlay described in `docs/plan.md`. Denilson decided: personal repository, name `exiled`, Svelte UI, private for now. The plan fixes Tauri, `item_parser` as the foundation and crafting rules in data files. The remaining choices went through the council (producer, rust-developer, web-developer, code-reviewer).

## Decision

1. **Cargo workspace** with `crates/item_parser` as a pure library (no Tauri) and `src-tauri` as the app. The parser is testable without webkit and reused by pricing, build and crafting.
2. **Item capture without synthetic input.** The player presses Ctrl+C in game, then the overlay hotkey, which reads the clipboard once. Tools such as Exiled Exchange 2 simulate Ctrl+C from their hotkey; we don't, to stay clearly inside the GGG policy ("reading from the screen or clipboard may only be performed once per manual key press"). Cost: two key presses instead of one.
3. **Svelte 5 + Vite, without SvelteKit.** No SSR, no server routes; one HTML entry per Tauri window (overlay, settings) loads less than a SPA with the Kit runtime.
4. **Windows is the app target.** The dev machine is WSL2 without webkit2gtk; the parser is tested there, the app is built and checked in CI on `windows-latest`. Cross-checking the Windows target from WSL fails in `tauri-build` and is not attempted.
5. **Security baseline for the app:** strict CSP (`default-src 'self'`), no `{@html}` with item text, no unused Tauri plugins/permissions, clipboard text that is not an item is dropped and never logged.
6. **Dependencies:** `regex`, `serde`, `thiserror` in the parser; `tauri-plugin-global-shortcut` and `tauri-plugin-clipboard-manager` in the app.
7. **Delivery in two PRs:** parser first (verifiable on any machine), then the Tauri shell (needs manual validation over the game on Windows).

## Consequences

- Mod `template` strings (`+#% to Fire Resistance`) still need normalization to match trade stat ids (sign, increased/reduced, local mods).
- Hand-written fixtures must be replaced or complemented by real captures from the game.
- If players find the two-key flow too slow, revisiting decision 2 needs a new ADR and a policy re-read.
