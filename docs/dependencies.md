# Dependencies

Direct dependencies of the workspace and why each one stays ([ADR 0004](adr/0004-minimal-external-dependencies.md)). Update this file in the same PR that adds, removes or replaces a dependency. Last audit: 2026-11-30.

"In the tree anyway" means Tauri, reqwest or another dependency already pulls the crate into the shipped app, so removing our direct use saves nothing in the binary.

## Rust

Tree size (normal dependencies including proc-macros, unique packages, the crate itself excluded; `cargo tree -e normal --prefix none`, recounted 2026-11-30 on the 1.0 integration): `file_log` 1 (`log`), `item_parser` 14, `domain` 15 (`item_parser` and what it already pulls; no new crate), `build` 24 (23 before `domain`), `log_watcher` 7 (`serde` and its derive; file polling with `std`, no file-watching crate), `hotkey` 7 (`serde` and its derive), `upgrades` 16 (`domain` and `item_parser`), `crafting` 28 (`serde`, its derive, `serde_json`, our `item_parser` with its `regex`, `domain` for the `CraftPlanner` adapter, and `sha2` with its 8 RustCrypto crates for the league data hash, all already in the app's tree through `tauri-codegen`, so the app adds none; own SplitMix64 PRNG instead of `rand`), `guide` 36 (`build`, `domain`, `serde_json`, `sha2`: all already in the app's tree), `pricing` 96 (95 before `domain`), `agent` 96 (`reqwest` 0.12 without `json`, `serde`, `serde_json`, `thiserror` and `domain`: all already in the tree through `pricing`; no async runtime), `telemetry` 97 (`reqwest`, `serde_json`, `getrandom` 0.3, `domain`, `item_parser`: all already in the app's tree), the app on `x86_64-pc-windows-msvc` 289 with every feature (`rfd` adds 1) (284 with the assistant, which adds 3: `agent`, `keyring-core` and `windows-native-keyring-store`; 281 before it; `domain`, our own crate, adds 1 through `pricing` and `build`; `hotkey` added 1 before it; 277 before `build` was wired into the app: it adds itself and `roxmltree`, the rest of its tree is already there; the other feature crates add only themselves). `xtask` 107 (dev-only, never built into the app: `reqwest` with `blocking` + `rustls-tls`, `serde`, `serde_json`, and our `crafting` to check the bundles it publishes).

| Crate | Where | Used for | Verdict |
|---|---|---|---|
| `regex` | `item_parser` | 6 patterns: advanced mod header, value + roll range, waystone tier, quality, stack size, annotations | **Keep.** In the tree anyway (`tauri-utils`, `urlpattern`). Hand-written parsers are possible but riskier for zero gain in the app; revisit only if `item_parser` must be standalone-light |
| `serde` (derive) | `item_parser`, `build`, `pricing`, `log_watcher`, `hotkey`, `crafting`, app | `Item`/`Quote` sent to the UI, settings, API responses | **Keep.** Required by Tauri commands; in the tree anyway |
| `thiserror` | `item_parser`, `build`, `pricing` | `ParseError` (3 variants), `build::Error`, `pricing::Error` (15 variants) | **Keep.** In the tree anyway (`tauri-utils`, `global-hotkey`, `json-patch`). Replaceable by manual `Display`/`Error` impls (~60 lines) if we ever want the libraries lighter |
| `serde_json` (dev) | `item_parser`, `build`, `log_watcher`, `hotkey` | Tests that pin the JSON shape of `Item` and `Build` | **Keep.** Dev-only, in the tree anyway |
| `base64` 0.22 | `build` | URL-safe base64 of Path of Building codes (lenient padding) | **Keep.** In the tree anyway (reqwest); a decoder of our own is ~30 lines but buys nothing in the app |
| `flate2` | `build` | zlib/gzip inflate of PoB codes, capped at 8 MiB | **Keep.** Decompression is not ours to write; in the tree anyway (`png`, via Tauri) |
| `roxmltree` 0.21 | `build` | Read-only XML of the PoB build, DTDs off | **Keep.** The only crate here not already in the app tree, but small, dependency-free and read-only; a hand-written XML parser would be the bigger risk |
| `reqwest` 0.12 (`json`, `rustls-tls`, no defaults; `agent` and app: `rustls-tls` only) | `pricing`, `agent`, app | HTTPS to poe2scout and the trade API; the assistant's requests to the AI provider (Anthropic Messages API, streamed: `Response::chunk` plus our own ~100-line SSE parser in `agent/src/sse.rs`, so no `stream` feature, `futures` or SSE crate); in the app (one dependency line), our site only: the build guide's passive tree data (`src-tauri/src/guide.rs`) and the crafting league data bundles (`src-tauri/src/crafting.rs`, `crafting::remote::Fetch`) | **Keep, upgrade candidate.** TLS and HTTP are not ours to write. `tauri-plugin-updater` brings reqwest **0.13**, so the app ships two reqwest versions; moving `pricing` to 0.13 (`rustls-no-provider` + the ring provider the updater already installs, or `rustls` with aws-lc) removes the duplicate. Separate PR: changes the TLS setup and root store (webpki-roots → platform verifier) |
| `sha2` 0.11 | `crafting` | SHA-256 of the published league data bundles (`crates/crafting/src/remote.rs`): the app checks every download and cached file against the hash in `index.json` | **Keep.** RustCrypto, same version Tauri already builds (`tauri-codegen`), so no new package in the app; a hash we write ourselves would be worse |
| `reqwest` 0.12 (`blocking`, `rustls-tls`, no defaults) | `xtask` (dev-only) | Downloads the pinned RePoE export for `cargo xtask crafting-data` | **Keep.** Same crate and major as `pricing`; `blocking` only adds what reqwest's own blocking client needs, and `xtask` is never a dependency of the app or the libraries |
| `serde_json` | `pricing`, `crafting`, `guide`, `agent`, app | JSON parsing (poe2scout, trade, the AI provider's stream), `settings.json`, crafting data and `weights.json`, the generated passive tree data and GGG's export (generator) | **Keep.** In the tree anyway |
| `tokio` (`sync`, `time`; dev: `macros`, `rt-multi-thread`) | `pricing` (`agent`: dev only, for `#[tokio::test]`) | `tokio::sync::Mutex` held across `.await` (single refresh of the price cache and the trade stat list); `tokio::time::sleep` while the build cost waits for the rate limiter; `#[tokio::test]` | **Keep.** `std::sync::Mutex` can't be held across `.await`; in the tree anyway (reqwest, Tauri) |
| `item_parser`, `domain`, `pricing`, `build`, `guide`, `upgrades`, `agent`, `telemetry`, `file_log`, `log_watcher`, `hotkey`, `crafting` (path) | `domain`, `build`, `pricing`, `crafting` (`item_parser`, to map Ctrl+C items onto the data), `upgrades` (`domain`, `item_parser`), `agent` (`domain`) (`build` as a dev-dependency, for the build cost tests; `domain` for the adapters of ADR 0009), app | Our own crates | Ours |
| `sha2` 0.11 | `guide` | SHA-256 of the passive tree data (generator and the app's check against `data/passive-tree/manifest.json`) | **Keep.** Same crate and version as `crafting` (above) and Tauri; hashing is not ours to write |
| `getrandom` 0.3 | `telemetry` | The random telemetry installation id (16 bytes from the OS) | **Keep.** In the tree anyway (`tauri` depends on getrandom 0.3 directly), so it adds no crate; `std` has no public OS randomness |
| `reqwest` 0.12, `serde_json` | `telemetry` | HTTPS to our telemetry backend and the aggregates download | Same versions and features as `pricing`: no new crate |
| `tauri` (`tray-icon`) | app | Window, tray, commands | **Keep.** The app shell (ADR 0001) |
| `tauri-build` (build) | app | `generate_context!`, capabilities | **Keep.** Required by Tauri |
| `tauri-plugin-clipboard-manager` | app | One clipboard read per key press | **Keep.** Native clipboard per OS; ADR 0001 |
| `tauri-plugin-global-shortcut` | app | The configurable hotkeys (price check, show/hide overlay, click-through) | **Keep.** Global hotkeys per OS; ADR 0001 |
| `windows-sys` 0.61 (`Win32_Foundation`, `Win32_System_DataExchange`, `Win32_System_Threading`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_WindowsAndMessaging`), Windows only | app | The one Ctrl+C of the one-key price check (ADR 0007): `SendInput`, `GetAsyncKeyState`, the foreground window's title, class and executable (`GetForegroundWindow`, `GetWindowTextW`, `GetClassNameW`, `GetWindowThreadProcessId`, `OpenProcess` + `QueryFullProcessImageNameW`), `GetClipboardSequenceNumber` | **Keep.** In the tree anyway with these exact features on (tao, muda, tray-icon, arboard, tokio and others pull `windows-sys` 0.61.2), so the direct use adds no crate and no feature. No crate of our own can call Win32 without it or `windows`; the `enigo`/`rdev` input crates were not taken (they add crates for one `SendInput` call) |
| `rfd` 0.17 (no default features), Windows only | app | The native Save dialog of the guide's **Save .build** (`IFileSaveDialog`, which asks before replacing a file), opened only on that click (`src-tauri/src/guide.rs::save_build_file`) | **Added** (guide feedback). Adds 1 crate to the app tree: on Windows it only needs `windows-sys` 0.61, already there (it turns on `Win32_System_Com` and `Win32_UI_Shell`). `tauri-plugin-dialog` was not taken: it pulls `tauri-plugin-fs` and, through `rfd`'s GTK backend, re-resolved the lockfile to older `tauri`/`gtk` versions. A hand-written `IFileSaveDialog` needs COM vtables `windows-sys` does not have (the `windows` crate would be much bigger) |
| `tauri-plugin-updater` | app | Signed auto-update | **Keep.** Signature checks are not ours to write; ADR 0003 |
| `log` | `file_log`, app | `log::info!`/`warn!`/`error!` in the app; `file_log` implements `log::Log` | **Keep.** In the tree anyway; the logger itself is ours (`crates/file_log`, ~200 lines) |
| `keyring-core` 1 + `windows-native-keyring-store` 1, Windows only | app | The assistant's API key (BYOK) in the Windows Credential Manager: one generic credential `anthropic-api-key.exiled`, persistence `Local` (not roaming); read, written and deleted only from `src-tauri/src/agent.rs`, error messages without the payload | **Added** (#66). The key must go to the OS keyring (CLAUDE.md), and secret storage is not ours to write. These two crates are the current form of the `keyring` crate (v4 split it into `keyring-core` plus one crate per store; same project, `open-source-cooperative/keyring-rs`, MIT OR Apache-2.0, maintained). Taking only the Windows store adds 2 crates to the app tree: the rest (`windows-sys` 0.61, `regex`, `zeroize`, `byteorder`, `log`) is already in it. `keyring` 3.6 would add `windows-sys` 0.60, a second version. Calling `CredWriteW`/`CredReadW` through `windows-sys` directly (~80 lines, no crate) is the fallback if these ever stop paying their way |

Logger (issue #25): the app used to install no logger, so every `log::warn!` went nowhere. It now installs `crates/file_log`, our own file logger on top of `log` (size-capped rotation, UTC timestamps, level from `EXILED_LOG`). `tauri-plugin-log` was not taken: it would add crates not in our tree (`fern`, `time`, `byte-unit`, among others) and a JS bridge with its own capability, for features we don't need (webview logs, several targets, its own formatter), while what we need fits in ~200 tested lines with no new crate.

## npm

Tree size: 49 packages installed (dev included); 1 in production (`@tauri-apps/api`).

| Package | Kind | Used for | Verdict |
|---|---|---|---|
| `@tauri-apps/api` | prod | `invoke` and events from the Svelte UI | **Keep.** The only alternative is the untyped `window.__TAURI__` global (`withGlobalTauri`), which widens what the webview exposes |
| `@tauri-apps/cli` | dev | `npm run tauri build` in CI and release | **Keep** |
| `svelte` | dev | UI framework (ADR 0001) | **Keep** |
| `@sveltejs/vite-plugin-svelte` | dev | Compiles `.svelte` in Vite, `vitePreprocess` for TypeScript | **Keep** |
| `vite` | dev | Dev server and production bundle | **Keep** |
| `svelte-check` | dev | `npm run check` (types and Svelte diagnostics in CI) | **Keep** |
| `typescript` | dev | Used by `svelte-check` and `vitePreprocess` | **Keep** |
| ~~`@tsconfig/svelte`~~ | dev | Base `tsconfig.json` | **Removed** (2026-11-30): its options (`verbatimModuleSyntax`, `sourceMap`, `esModuleInterop`) are now inline in `tsconfig.json` |
| `@fission-ai/openspec` 2.2.0 | tool (`npx`, not in `package.json`) | `openspec validate --all --strict` locally and in CI (`openspec.yml`); specs in `openspec/` | **Keep.** Required by the rule that every application repo uses OpenSpec (Denilson, 2026-11-30). Run through `npx` with a pinned version, so it is not installed with the app's packages and never ships |
| ~~`@types/node`~~ | dev | Types for `process.env.TAURI_DEV_HOST` in `vite.config.ts` | **Removed** (2026-11-30): `TAURI_DEV_HOST` only matters for mobile dev on a device; the app is desktop only |

Not a package: the Cinzel heading font (SIL OFL 1.1, the site's Basic Latin subset, weights 600–700, ~15 kB) is a file of the app, `public/fonts/cinzel-latin.woff2`, with its licence in `public/fonts/Cinzel-OFL.txt`; Vite bundles it, nothing is fetched at run time. Body text uses the system's serif fonts.

## External services

| Service | Used for | Verdict |
|---|---|---|
| poe2scout (`api.poe2scout.com`) | Aggregated prices of currency and uniques | **Single price source** (ADR 0004) |
| PoE 2 trade API (`/api/trade2`) | Rare prices | Optional, off by default (ADR 0002) |
| `exiled.denilsonlehner.com/updates/` | Auto-update manifest and installers | Ours (ADR 0003) |
| Anthropic Messages API (`api.anthropic.com`) | The assistant (Phase 5), with the player's own key (BYOK) | Optional: only when the player saves a key and sends a message. The player pays Anthropic; exiled hosts no AI and charges nothing (Denilson, 2026-11-30). Other providers can come later behind `agent::LlmProvider` |
| Craft of Exile | — | **Not used** (ADR 0004) |

## Licenses

The repository is MIT ([`LICENSE`](../LICENSE)). Checked 2026-11-30 with `cargo metadata` over the locked tree: every Rust package is under a permissive license (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, Unlicense, BSL-1.0, CC0, CDLA-Permissive-2.0) or offers one as an alternative (`r-efi` is `MIT OR Apache-2.0 OR LGPL-2.1-or-later`; we take MIT or Apache). The only weak-copyleft license is MPL-2.0 (`cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors`, pulled in by Tauri): file-level, we ship them unmodified, so it does not reach our code. A new dependency must be MIT-compatible; GPL, AGPL and LGPL-only crates are not allowed.
