# Contributing

Thanks for your interest. Contributions are welcome; please keep them small and focused (one topic per pull request). Code, comments and docs are in English.

## Workflow

- Branch from an up-to-date `main` and open a pull request against `main`.
- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `refactor:`, `docs:`, `chore:`).
- Behavior changes go through [OpenSpec](openspec/) first: add a change under `openspec/changes/` before the implementation. Bug fixes and refactors with no behavior change need a `Spec: <capability>/<requirement>` line in the commit and PR instead.

## Checks to run

```sh
cargo fmt --all --check
cargo clippy --workspace --exclude exiled --all-targets -- -D warnings
cargo test --workspace --exclude exiled
npm run check && npm run build
npx --yes @fission-ai/openspec@2.2.0 validate --all --strict --no-interactive
```

## Non-negotiables (GGG third-party policy)

A change that breaks any of these is out of scope, no matter who asks (full text in [CLAUDE.md](CLAUDE.md)):

- One server action per key press: the only input sent to the game is a single Ctrl+C on a manual price-check hotkey press, plus, for the opt-in vendor search hotkey (off by default), Ctrl+F, Ctrl+A and Ctrl+V once each on a manual press ([ADR 0010](docs/adr/0010-vendor-search-hotkey.md)).
- Clipboard read only once per manual key press; never log clipboard text that is not an item.
- No game memory reads, no client file changes, no information the game does not show.
- `Client.txt` is read-only, opt-in and never locked, written or truncated.
- No credentials in code or binaries; user API keys go to the OS keyring.
- Telemetry is opt-in and off by default.
- Keep the "not affiliated with Grinding Gear Games" notice in the README and the UI.

By contributing you agree your work is licensed under the [MIT License](LICENSE).
