# 0003. Auto-update with the Tauri updater, served from our site

- Status: accepted
- Date: 2026-11-29

## Context

Players install exiled from an NSIS installer. Without updates, every fix (a new league's data, a changed item format, a trade API change) needs a manual download. Denilson decided (issue #9): automatic updates with the official Tauri updater, served from the public site (#4), never installed without the player's consent.

## Decision

1. **Source: the official `tauri-plugin-updater`,** used from Rust only. The webview gets no updater permission; the UI calls three app commands (`check_update`, `pending_update`, `install_update`) in `src-tauri/src/updater.rs`. No `tauri-plugin-process`: Windows relaunches through the installer, and `AppHandle::restart` covers the rest. The webview CSP is unchanged.
2. **Endpoint: `https://exiled.denilsonlehner.com/updates/latest.json`,** a static file in the site bucket (prefix `updates/`, owned by `release.yml` of this repository; the site's own deploy, in the private `delehner/exiled-site` repository, never touches it). Installers live next to it as `updates/exiled_<version>_x64-setup.exe`. The app refuses any installer URL that is not HTTPS on that host, whatever `latest.json` says.
3. **Signing: minisign keys from `tauri signer generate`.** The public key is committed in `plugins.updater.pubkey` (`tauri.conf.json`); the private key and its password are secrets of the GitHub Environment `release` (tags `v*` only), seen only by the signing step of `release.yml`, which runs after the unsigned build so no install or build script can read them. `requireSignedVersion` is on from the first release, so a tampered `latest.json` can't pair a new version number with an older signed installer. The release workflow refuses to publish while the public key is the placeholder.
4. **Consent: check, then ask.** The app checks once at startup, in the background (never blocking the hotkeys), and when the player asks ("Check for updates" in the settings; the tray later). A found update shows a small, dismissible banner "Update X available — Install and restart". Nothing is downloaded before that click. Errors from the startup check are only logged; a check the player asked for shows them in a muted line.
5. **Install: NSIS in passive mode** (progress bar, no questions; the app is installed per user, so no UAC prompt) and the installer relaunches the app.
6. **No telemetry.** The only requests are GETs of `latest.json` and, after the click, the installer, both to our site. Nothing about the player or the machine is sent beyond what any HTTP request carries (the updater's User-Agent and IP address); the site keeps no analytics.

## Consequences

- Losing the private key or its password ends updates for everyone already installed: a new key means a manual reinstall. The key and password need a backup outside the dev machine.
- A compromised GitHub account can sign and publish a release. The tag is a pending step for Denilson; publishing uses a dedicated release role in `delehner/exiled-site` (only `updates/*` and the invalidation) that trusts only the OIDC subject `repo:delehner@39555258/exiled@1477145544:environment:release`, and the environment only accepts tags `v*` on commits of `main`.
- Installers are cached for a year at the edge (immutable names), so a published version is never replaced; a bad release is fixed by a newer version.
- If players ever need a way to turn update checks off, that is a new setting and an update to this ADR.
