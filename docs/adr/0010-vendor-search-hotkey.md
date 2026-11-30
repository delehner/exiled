# 0010. Opt-in vendor search hotkey: Ctrl+F, Ctrl+A, Ctrl+V once per press

- Status: accepted
- Date: 2026-11-30
- Extends: [ADR 0007](0007-one-key-price-check.md) (the only input sent to the game was one Ctrl+C)

## Context

The vendor helper (OpenSpec change `vendor-helper`) makes a search string from the build that the player copies and pastes in the vendor window's search box. Denilson decided (2026-11-30, a structured question) that one press of a hotkey should do the Ctrl+F and the paste, so the game highlights the items, the same as the Awakened PoE Trade stash search: client-side highlighting only, no server action. It changes the project rule on input sent to the game, and it is off by default.

GGG's rules quoted in ADR 0007 still apply: macros are invoked manually, each invocation has one set function that does not cycle between actions, and the clipboard is read only once per manual key press. Here the one function is "fill the in-game search box with this text"; the three keys are the steps of it, sent once, in a fixed order.

## Decision

1. **A fourth hotkey, "Vendor search hotkey", off by default**, with its own checkbox in the settings and a configurable key (default **F6**: free in the game, which binds F1 and F8, and next to F2-F4; Awakened PoE Trade and Exiled Exchange 2 use F5 and F9). It is registered only while the setting is on; its key is reserved either way (another hotkey cannot take it). The key cannot be Ctrl+F, Ctrl+A or Ctrl+V (already refused for every hotkey).
2. **One press, once, in this order**, only with the setting on and Path of Exile 2 as the foreground window (the same check as the price check; otherwise the press does nothing, not even a message): save the clipboard text; write exiled's own search text; send Ctrl+F, Ctrl+A, Ctrl+V (one `SendInput` batch each, with short waits between so the game opens the box before the next key); wait for the game to read the clipboard; write the saved text back. No Enter (the game highlights as the text changes), no click, no cursor movement, no other key.
3. **The text** is the search of the Vendor section as the player left it (preset and turned-off terms, kept in memory, set by that section), or "Upgrades for my build" with every term on before they chose anything. Item levels come only from a planner already loaded: a press never loads data. Without an imported build, or an empty search, nothing is sent and the overlay shows a toast.
4. **Never repeated:** a press while another runs, the price check's included (one shared guard in `capture::INPUT`), is dropped, and so is a press within 600 ms of the end of a run (the auto-repeat of a held key); the game must still be in front before each of the three keys, otherwise the rest is not sent and the clipboard is restored; no timer, file change, screen read or other trigger starts it. The Shift/Alt the hotkey left held are released and a held Ctrl is left alone, as in ADR 0007.
5. **The clipboard** is read once per press, only to put it back. If it held something that is not text, it is not restored; if something else wrote the clipboard after our text (the player copied), the old text is not put back over it.
6. The key events and the order of the steps are pure data in `crates/hotkey` (`press`), tested in CI, including that the clipboard is saved first and restored last, also when sending fails. The price check's Ctrl+C uses the same `chord`.
7. **Key taken by an old setting:** if F6 is already another hotkey in a file from before this one, the vendor search takes the first free of F7, F10, F11.

## Consequences

- exiled sends input to the game in a second case; CLAUDE.md, the README, CONTRIBUTING and `docs/install.md` list exactly this and nothing else. Any other synthetic input needs a new ADR.
- The syntax of the search comes from community tools, not GGG; the waits and whether the box takes the text without Enter must be confirmed in the game (`docs/research/vendor-search.md`).
- The stash search is the same Ctrl+F box, so the press may fill it too, but nothing is claimed until confirmed in the game.
- A game running as administrator blocks the keys (Windows UIPI), as for the price check; the log says so and the overlay shows a toast.
