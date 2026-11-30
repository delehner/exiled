# Dependencies

Direct dependencies of the workspace and why each one stays ([ADR 0004](adr/0004-minimal-external-dependencies.md)). Update this file in the same PR that adds, removes or replaces a dependency. Last audit: 2026-11-30.

"In the tree anyway" means Tauri, reqwest or another dependency already pulls the crate into the shipped app, so removing our direct use saves nothing in the binary.

## Rust

Tree size (normal dependencies including proc-macros, unique packages, the crate itself excluded; `cargo tree -e normal --prefix none`, recounted 2026-11-30): `file_log` 1 (`log`), `item_parser` 14, `domain` 15 (`item_parser` and what it already pulls; no new crate), `build` 24 (23 before `domain`), `log_watcher` 7 (`serde` and its derive; file polling with `std`, no file-watching crate), `hotkey` 7 (`serde` and its derive), `pricing` 96 (95 before `domain`), the app on `x86_64-pc-windows-msvc` 281 (`domain`, our own crate, adds 1 through `pricing` and `build`; `hotkey` added 1 before it; 277 before `build` was wired into the app: it adds itself and `roxmltree`, the rest of its tree is already there).

| Crate | Where | Used for | Verdict |
|---|---|---|---|
| `regex` | `item_parser` | 6 patterns: advanced mod header, value + roll range, waystone tier, quality, stack size, annotations | **Keep.** In the tree anyway (`tauri-utils`, `urlpattern`). Hand-written parsers are possible but riskier for zero gain in the app; revisit only if `item_parser` must be standalone-light |
| `serde` (derive) | `item_parser`, `build`, `pricing`, `log_watcher`, `hotkey`, app | `Item`/`Quote` sent to the UI, settings, API responses | **Keep.** Required by Tauri commands; in the tree anyway |
| `thiserror` | `item_parser`, `build`, `pricing` | `ParseError` (3 variants), `build::Error`, `pricing::Error` (15 variants) | **Keep.** In the tree anyway (`tauri-utils`, `global-hotkey`, `json-patch`). Replaceable by manual `Display`/`Error` impls (~60 lines) if we ever want the libraries lighter |
| `serde_json` (dev) | `item_parser`, `build`, `log_watcher`, `hotkey` | Tests that pin the JSON shape of `Item` and `Build` | **Keep.** Dev-only, in the tree anyway |
| `base64` 0.22 | `build` | URL-safe base64 of Path of Building codes (lenient padding) | **Keep.** In the tree anyway (reqwest); a decoder of our own is ~30 lines but buys nothing in the app |
| `flate2` | `build` | zlib/gzip inflate of PoB codes, capped at 8 MiB | **Keep.** Decompression is not ours to write; in the tree anyway (`png`, via Tauri) |
| `roxmltree` 0.21 | `build` | Read-only XML of the PoB build, DTDs off | **Keep.** The only crate here not already in the app tree, but small, dependency-free and read-only; a hand-written XML parser would be the bigger risk |
| `reqwest` 0.12 (`json`, `rustls-tls`, no defaults) | `pricing` | HTTPS to poe2scout and the trade API | **Keep, upgrade candidate.** TLS and HTTP are not ours to write. `tauri-plugin-updater` brings reqwest **0.13**, so the app ships two reqwest versions; moving `pricing` to 0.13 (`rustls-no-provider` + the ring provider the updater already installs, or `rustls` with aws-lc) removes the duplicate. Separate PR: changes the TLS setup and root store (webpki-roots → platform verifier) |
| `serde_json` | `pricing`, app | JSON parsing (poe2scout, trade), `settings.json` | **Keep.** In the tree anyway |
| `tokio` (`sync`, `time`; dev: `macros`, `rt-multi-thread`) | `pricing` | `tokio::sync::Mutex` held across `.await` (single refresh of the price cache and the trade stat list); `tokio::time::sleep` while the build cost waits for the rate limiter; `#[tokio::test]` | **Keep.** `std::sync::Mutex` can't be held across `.await`; in the tree anyway (reqwest, Tauri) |
| `item_parser`, `domain`, `pricing`, `build`, `file_log`, `log_watcher`, `hotkey` (path) | `domain`, `build`, `pricing` (`build` as a dev-dependency, for the build cost tests; `domain` for the adapters of ADR 0009), app | Our own crates | Ours |
| `tauri` (`tray-icon`) | app | Window, tray, commands | **Keep.** The app shell (ADR 0001) |
| `tauri-build` (build) | app | `generate_context!`, capabilities | **Keep.** Required by Tauri |
| `tauri-plugin-clipboard-manager` | app | One clipboard read per key press | **Keep.** Native clipboard per OS; ADR 0001 |
| `tauri-plugin-global-shortcut` | app | The configurable hotkeys (price check, show/hide overlay, click-through) | **Keep.** Global hotkeys per OS; ADR 0001 |
| `windows-sys` 0.61 (`Win32_Foundation`, `Win32_System_DataExchange`, `Win32_System_Threading`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_WindowsAndMessaging`), Windows only | app | The one Ctrl+C of the one-key price check (ADR 0007): `SendInput`, `GetAsyncKeyState`, the foreground window's title, class and executable (`GetForegroundWindow`, `GetWindowTextW`, `GetClassNameW`, `GetWindowThreadProcessId`, `OpenProcess` + `QueryFullProcessImageNameW`), `GetClipboardSequenceNumber` | **Keep.** In the tree anyway with these exact features on (tao, muda, tray-icon, arboard, tokio and others pull `windows-sys` 0.61.2), so the direct use adds no crate and no feature. No crate of our own can call Win32 without it or `windows`; the `enigo`/`rdev` input crates were not taken (they add crates for one `SendInput` call) |
| `tauri-plugin-updater` | app | Signed auto-update | **Keep.** Signature checks are not ours to write; ADR 0003 |
| `log` | `file_log`, app | `log::info!`/`warn!`/`error!` in the app; `file_log` implements `log::Log` | **Keep.** In the tree anyway; the logger itself is ours (`crates/file_log`, ~200 lines) |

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

## External services

| Service | Used for | Verdict |
|---|---|---|
| poe2scout (`api.poe2scout.com`) | Aggregated prices of currency and uniques | **Single price source** (ADR 0004) |
| PoE 2 trade API (`/api/trade2`) | Rare prices | Optional, off by default (ADR 0002) |
| `exiled.denilsonlehner.com/updates/` | Auto-update manifest and installers | Ours (ADR 0003) |
| Craft of Exile | — | **Not used** (ADR 0004) |

## Licenses

The repository is MIT ([`LICENSE`](../LICENSE)). Checked 2026-11-30 with `cargo metadata` over the locked tree: every Rust package is under a permissive license (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, Unlicense, BSL-1.0, CC0, CDLA-Permissive-2.0) or offers one as an alternative (`r-efi` is `MIT OR Apache-2.0 OR LGPL-2.1-or-later`; we take MIT or Apache). The only weak-copyleft license is MPL-2.0 (`cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors`, pulled in by Tauri): file-level, we ship them unmodified, so it does not reach our code. A new dependency must be MIT-compatible; GPL, AGPL and LGPL-only crates are not allowed.
