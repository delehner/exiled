# Releasing exiled

A release is a signed NSIS installer published to the auto-update endpoint `https://exiled.denilsonlehner.com/updates/latest.json` ([ADR 0003](adr/0003-auto-update.md)). Installed apps see it on their next start (or "Check for updates") and offer "Install and restart".

## One-time setup

1. **Updater key.** Run `.scripts/exiled/updater-key.sh` from the workspace (outside git). It runs `tauri signer generate` into `~/.tauri/exiled.key` (asks for a password, never prints it), sets the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and prints the public key. Back up the key and the password outside the machine: losing either ends updates for every installed copy.
2. **Public key.** Replace the `TODO` in `plugins.updater.pubkey` of `src-tauri/tauri.conf.json` with the contents of `~/.tauri/exiled.key.pub` (one base64 line) and merge it. Until then the app never checks for updates and `release.yml` refuses to publish.
3. **Infrastructure.** The site and its infrastructure live in the private `delehner/exiled-site` repository. Its deploy role must trust this repository's tags `refs/tags/v*` and allow writes under `updates/` in the site bucket; set its ARN as the repository variable `AWS_DEPLOY_ROLE_ARN` here (Settings → Secrets and variables → Actions → Variables).

## Cutting a release

1. Bump the version to `X.Y.Z` in the three places, in one PR, and merge it:
   - `src-tauri/tauri.conf.json` (`version`: what the updater compares),
   - `src-tauri/Cargo.toml` (`version`), then `cargo update -p exiled` so `Cargo.lock` follows,
   - `package.json` (`version`), then `npm install --package-lock-only`.
2. Optionally add a `## [X.Y.Z]` section to `CHANGELOG.md`.
3. Tag the merged commit on `main` with an annotated tag and push it:

   ```sh
   git switch main && git pull
   git tag -a vX.Y.Z -m "exiled X.Y.Z" -m "- What changed for players"
   git push origin vX.Y.Z
   ```

   The tag message becomes the release notes in `latest.json`; with a lightweight tag or an empty message, the `CHANGELOG.md` section is used, then `exiled X.Y.Z`.

The tag is a pending step for Denilson (ADR 0008 of the handbook): agents prepare the bump PR, he pushes the tag.

## What CI does

[`.github/workflows/release.yml`](../.github/workflows/release.yml), on push of a `v*` tag (or by hand: workflow_dispatch with an existing tag, run from that same tag, since the deploy role trusts tag refs only):

1. **verify** (Linux): the tag is `vX.Y.Z`; `tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` and `Cargo.lock` all say `X.Y.Z`; the updater public key is a real key, `createUpdaterArtifacts` is on and the endpoint is ours.
2. **build** (Windows): `npm run tauri build` with the signing secrets produces `exiled_X.Y.Z_x64-setup.exe` and its `.sig` (the signature carries the version). No AWS credentials in this job.
3. **publish** (Linux, OIDC role, no signing key): builds `latest.json` (version, notes, `pub_date`, `platforms.windows-x86_64` with the signature and the installer URL), uploads installer and signature to `s3://<bucket>/updates/` (cached for a year), then `latest.json` last (`no-cache`), and invalidates `/updates/latest.json`. A version already published from a different build is refused; re-running the job with the same artifact is fine.

The CI build in `ci.yml` stays unsigned (`--no-sign`) and is only for testing.

## Fixing a bad release

Published installers are never replaced (immutable names, long cache). Fix forward: bump to the next version and tag again. To stop a bad update from spreading meanwhile, re-run only the **publish** job of the previous good release's workflow run (its artifact is kept for 30 days): it uploads the same files again and points `latest.json` back at that version. Apps that already updated stay on the bad version until the fix (downgrades are off). A whole new run of an old tag rebuilds the installer and is refused, by design.
