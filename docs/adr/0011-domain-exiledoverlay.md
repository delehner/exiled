# 0011. Public domain exiledoverlay.com

- Status: accepted
- Date: 2026-12-01

## Context

The site, the update channel and the data lived under Denilson's personal domain (`exiled.denilsonlehner.com`, API at `exiled-api.denilsonlehner.com`). Before 1.0 he decided to move exiled to its own domain, `exiledoverlay.com`. Builds already installed (test builds) poll the old update URL and, per ADR 0003, refuse an installer outside the old host.

## Decision

1. **New hosts:** `exiledoverlay.com` (and `www`) for the site, `updates/` and `telemetry/`; `api.exiledoverlay.com` for the telemetry API. The 1.0 app uses them from day one, including the User-Agent contact URL.
2. **Old hosts keep working**, serving the same content from the same bucket and API, for 1.0 and a few months after (until the installed base on old builds is gone). Only HTML pages of the old host answer `301` to the new one; `latest.json`, installers, data and the API are never redirected.
3. **Two update endpoints** in `tauri.conf.json`, new first, old second: the Tauri updater (`tauri-plugin-updater` 2.x) tries the next endpoint when one fails.
4. **The installer URL in `latest.json` stays on the old host** while old builds exist, because they only trust installers there; the new app trusts both hosts. Moving the URL to the new host is a one-line change in `release.yml` once the old builds are gone.
5. **The bucket keeps its name** (`us-east-1-exiled.denilsonlehner.com`, named after the first alias by the website module): renaming it would recreate a bucket with the release channel.

ADR 0003 stays as written: its endpoint is still served and still polled by old builds.

## Consequences

- Two CloudFront distributions serve one bucket; `release.yml` and `data.yml` invalidate both.
- The old domain must stay registered and its DNS records alive for as long as the old hosts serve.
