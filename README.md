# exiled

Desktop overlay for Path of Exile 2: price check, build guide with build cost, buy-vs-craft guide and a bring-your-own-key LLM assistant that uses those tools.

> **exiled is not affiliated with or endorsed by Grinding Gear Games.** Path of Exile is a trademark of Grinding Gear Games.

## Status

Early development. What exists today:

- `crates/item_parser`: parses the item text the game puts on the clipboard (Ctrl+C and Ctrl+Alt+C) into a typed model, with fixture tests.

See [`docs/plan.md`](docs/plan.md) for the full plan and phases.

## What the app reads (and what it never does)

exiled is strictly read-only and follows the [GGG third-party policy](https://www.pathofexile.com/developer/docs#policy):

- It reads the clipboard **only when you press its hotkey**, once per key press. You copy the item in game with Ctrl+C yourself; exiled never sends keys to the game.
- It never reads game memory, moves the cursor, clicks for you, or modifies game files.
- Clipboard text that is not a Path of Exile item is discarded and never logged.

## Development

```sh
cargo test -p item_parser
cargo clippy -p item_parser --all-targets -- -D warnings
```

The overlay app (Tauri 2 + Svelte) targets Windows, where the game runs; the parser builds and tests on any platform.

## License

Not yet licensed (all rights reserved) while the repository is private. Third-party notices are in [`NOTICE`](NOTICE).
