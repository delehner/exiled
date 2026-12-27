# Releasing exiled

A release is a signed NSIS installer published to the auto-update endpoint `https://exiledoverlay.com/updates/latest.json` ([ADR 0003](adr/0003-auto-update.md)). Installed apps see it on their next start (or "Check for updates") and offer "Install and restart".

The old host `exiled.denilsonlehner.com` serves the same bucket from its own distribution until at least 2027-06-11 ([ADR 0011](adr/0011-domain-exiledoverlay.md)); `release.yml` invalidates both. `latest.json` points the installer at `exiledoverlay.com`.

## One-time setup

1. **GitHub Environment `release`** (done): only tags `v*` may deploy to it. It holds the signing secrets and the AWS role secret, so a branch or a PR workflow can't read them.
2. **Updater key** (done): `.scripts/exiled/updater-key.sh` (in the workspace, outside git) ran `tauri signer generate` into `~/.tauri/exiled.key` and printed the public key, now committed in `plugins.updater.pubkey` of `src-tauri/tauri.conf.json` (minisign key id `D9B60283947D8D87`). Keep a backup of the key and its password outside the machine: losing either ends updates for every installed copy.
3. **Signing secrets in the environment:** `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` must be secrets of the `release` environment, not of the repository. `.scripts/exiled/updater-key.sh --reenviar-secrets` sets them there (asks for the password, never prints it) and deletes the repository-level copies.
4. **Infrastructure:** the site lives in the private `delehner/exiled-site` repository. Its release role (writes under `updates/` in the site bucket and invalidates the distribution; also needs `s3:ListBucket` on `updates/` and `cloudfront:ListDistributions`) trusts the OIDC subject `repo:delehner@39555258/exiled@1478021704:environment:release`. This repository uses immutable OIDC subjects (owner and repository IDs), and jobs with an environment get `environment:<name>` instead of the ref. Its ARN is the secret `AWS_RELEASE_ROLE_ARN` of the `release` environment, set by the exiled-site post-merge steps. It is a secret, not a variable, because Actions masks secrets in logs and the ARN carries the AWS account ID.

## Versioning

Versions are `MAJOR.MINOR.PATCH`, but the bump follows Denilson's policy, not the commit types (a `feat:` does not by itself mean MINOR):

| Bump | When | Example |
|---|---|---|
| **MAJOR** | A big change to the overlay | a redesign, a new assistant (AI) |
| **MINOR** | A new Path of Exile 2 league | support and data for the new league |
| **PATCH** | Adjustments and fixes within a league | bug fixes, new small features, visual tweaks such as the v2 sweep |

A branch name is never the version. The `release-manager` picks the version from this table and writes it in the release PR.

## Cutting a release

Releases are cut by the `release-manager` agent (delehner-core plugin), authorized by Denilson on 2026-11-30. Denilson's only step is merging the release PR.

1. **Release PR (agent, draft):** bump the version to `X.Y.Z` in the three places and add a `## [X.Y.Z]` section to `CHANGELOG.md`, in one PR opened as draft:
   - `src-tauri/tauri.conf.json` (`version`: what the updater compares),
   - `src-tauri/Cargo.toml` (`version`), then `cargo update -p exiled` so `Cargo.lock` follows,
   - `package.json` (`version`), then `npm install --package-lock-only`.
   Before it leaves draft: the rule suite is green (`RULES.md`, workflow **Rules**), and if anything visual changed since the last tag (UI, HUD, icons, windows, layouts, on-screen text), the site (`delehner/exiled-site`) is updated in the same release package (guides, screenshots in all 7 languages, every affected page) and the PR body or the new CHANGELOG section has a line `Site: delehner/exiled-site#<n>` (rule R-SITE-001, checked by `scripts/check-site-update.mjs`).
2. **Merge (Denilson):** he marks the PR ready for review and merges it.
3. **Tag (agent):** on the merge commit on `main`, create an annotated tag with the release notes and push only that tag:

   Only plain `vX.Y.Z` tags are accepted (no pre-releases for now), and the tagged commit must be on `main`.

   ```sh
   git fetch origin && git switch --detach <merge commit>
   git tag -a vX.Y.Z --cleanup=whitespace -F notes.md
   git push origin refs/tags/vX.Y.Z
   ```

   The tag message becomes the release notes in `latest.json`; with a lightweight tag or an empty message, the `CHANGELOG.md` section is used, then `exiled X.Y.Z`. `--cleanup=whitespace` keeps Markdown headings (`#` lines) in the notes. A pushed tag is never deleted, moved or force-pushed; a mistake is fixed forward with the next version.
4. **Verify (agent):** watch the **App: Release** run to the end, then check that `https://exiledoverlay.com/updates/latest.json` shows `X.Y.Z` and that its `platforms.windows-x86_64.url` (the installer) answers `200`.

## What CI does

[`.github/workflows/release.yml`](../.github/workflows/release.yml), on push of a `v*` tag (or by hand: workflow_dispatch with an existing tag, run from that same tag, since the `release` environment accepts tag refs only):

1. **verify** (Linux): the tag is `vX.Y.Z` and on `main`; `tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` and `Cargo.lock` all say `X.Y.Z`; the updater public key is a real key, `createUpdaterArtifacts` is on and the endpoint is ours.
2. **build** (Windows, no environment, no secrets): `npm ci` and `tauri build --no-sign`; keeps the unsigned installer as an artifact.
3. **sign** (Linux, environment `release`, no AWS): sparse checkout of `package.json`/`package-lock.json`, `npm ci --ignore-scripts` (the Tauri CLI is a prebuilt binary; no install script runs), downloads the installer and runs only `tauri signer sign --app-version X.Y.Z` with the signing secrets, producing `exiled_X.Y.Z_x64-setup.exe.sig`.
4. **tree-data** (Linux, no secrets): downloads GGG's passive tree export at the commit pinned in `data/passive-tree/manifest.json`, regenerates the build guide's data file with `gen-passive-tree --check` (fails if the export or the output does not match the manifest's hashes) and keeps it as an artifact.
5. **publish** (Linux, environment `release`, OIDC role `AWS_RELEASE_ROLE_ARN`, no signing key, nothing compiled): checks the signature carries the version and comes from the committed public key, builds `latest.json` (version, notes, `pub_date`, `platforms.windows-x86_64` with the signature and the installer URL), uploads installer and signature to `s3://<bucket>/updates/` (cached for a year), the passive tree data to `updates/data/passive-tree/` (content-addressed, cached for a year), then `latest.json` last (`no-cache`), and invalidates `/updates/latest.json`. A version already published from a different build is refused; re-running the job with the same artifact is fine.
6. **crafting-data-build** (Linux, no environment, no secrets, after verify, independent of the installer): `cargo run --locked -p xtask -- crafting-publish` builds every league of `xtask/rules/` from its pinned RePoE export, checks each bundle the way the app does, and keeps the SHA-256-named bundles and `index.json` as an artifact.
7. **crafting-data** (Linux, environment `release`, same OIDC role, nothing compiled): downloads that artifact, uploads the bundles to `s3://<bucket>/updates/crafting-data/<league>/` (immutable, cached a year), then `index.json` last (`no-cache`), and invalidates `/updates/crafting-data/index.json`. The game-derived data never enters git; layout and the app's download, verification and fallback in [`data/README.md`](../data/README.md#publishing). The same two jobs build (`cargo run --locked -p xtask -- item-text`, from the official trade sites; a failure there only warns) and publish the item text dictionaries under `updates/data/item-text/` (files first, `index.json` last, also invalidated), and the Build Planner export ids (`cargo run --locked -p xtask -- build-export-data --check`, only the file `data/build-export/manifest.json` names; a failure there only warns) under `updates/data/build-export/`. Fits the release role as is (writes under `updates/`). Same inputs give the same bundle hash, so a release without data changes uploads nothing new; re-running these two jobs republishes the data.

Invariant: no job that holds a secret or an OIDC token compiles or runs project code (Cargo build scripts, proc-macros, npm install scripts). Building happens in jobs without an environment and without `id-token`; the jobs with credentials only download artifacts and run the Tauri signer or the AWS CLI.

Releases run one at a time (concurrency group `release`, never cancelled): a second tag waits for the first to finish, so `latest.json` ends up pointing at the last tag pushed. Push tags in version order.

The CI build in `app.yml` stays unsigned (`--no-sign`) and is only for testing.

## Publishing data without a release

The game-derived data (crafting league bundles and the build guide's passive tree) can change without a new app version: **App: Data** ([`.github/workflows/data.yml`](../.github/workflows/data.yml)) runs the same data jobs as the release from `main`, by hand (Actions → App: Data → Run workflow, branch `main`) and every Monday. It builds in jobs without an environment or secrets (`tree-data`, `crafting-data-build`, same commands as above), then **publish** (environment `data`, nothing compiled) uploads the tree file to `updates/data/passive-tree/`, the bundles to `updates/crafting-data/<league>/`, the item text dictionaries to `updates/data/item-text/` and the Build Planner export ids to `updates/data/build-export/`, each `index.json` last, and invalidates the indexes. Run it on launch day after the trade sites show 1.0's stats, so other client languages read the new texts. Installed apps pick the new index up the next time the Craft view loads its data (at most every 10 minutes for a fallback, else on the next start).

- **Environment `data`:** deployment branch `main` only; one secret, `AWS_DATA_ROLE_ARN`, and no signing key. Its role (`us-east-1-exiled-data-production`, `iac/production/us-east-1/site/data-role.tf` in `delehner/exiled-site`) trusts `repo:delehner@39555258/exiled@1478021704:environment:data` and can only write under `updates/crafting-data/` and `updates/data/`: never `latest.json` nor an installer.
- **What goes out this way:** new pins or rules in `xtask/rules/<league>/` and a new `data/passive-tree/manifest.json`, once merged to `main`. A rule that needs a newer engine goes out with a release instead: apps that cannot load a bundle keep their previous cache or fall back to the synthetic league. The tree file is only used by apps whose compiled manifest names it.
- Same inputs give the same bytes, so a run without data changes uploads nothing new. A data run and a release's `crafting-data` job both write `index.json`; the last one wins, and every name it points to is already there.

## Fixing a bad release

Published installers are never replaced (immutable names, long cache). Fix forward: bump to the next version and tag again. To stop a bad update from spreading meanwhile, re-run only the **publish** job of the previous good release's workflow run (its artifact is kept for 30 days): it uploads the same files again and points `latest.json` back at that version. Apps that already updated stay on the bad version until the fix (downgrades are off). A whole new run of an old tag rebuilds the installer and is refused, by design. Step-by-step commands, and the launch-day patch flow: [`launch-day.md`](launch-day.md).
