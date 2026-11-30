# Icon concepts

Three original concepts for the app icon (window, tray and installer). No Grinding Gear Games art, logos, fonts or trademarks. Denilson picked concept 2, **Ember eye** (2026-11-30): it is the app icon in `src-tauri/icons/` (window, tray, installer) and `src/assets/app-icon.svg` (launcher button and overlay header).

| Concept | File | Idea |
|---|---|---|
| 1. Severed ring | `severed-ring.svg` | A gold ring with a shard of ember cast out of it |
| 2. Ember eye | `ember-eye.svg` | A watchful eye with an ember iris and a slit pupil |
| 3. Cast-out shield | `cast-out-shield.svg` | A shield with an "E" whose middle bar is pushed out through the edge |

`comparison.png` shows each at 16, 32, 64 and 256 px (1:1) on dark and light backgrounds, plus the 16 px render zoomed 8x. `png/` has the renders (16 to 1024 px).

Re-render after editing an SVG (`@resvg/resvg-js`, pinned, installed in a scratch folder under `~/.cache`, not in this repo):

```sh
repo="$PWD"
mkdir -p ~/.cache/exiled-resvg && cd ~/.cache/exiled-resvg && npm init -y >/dev/null && npm install --save-exact @resvg/resvg-js@2.6.2
cp "$repo/design/icon-concepts/render.mjs" . && node render.mjs "$repo/design/icon-concepts"
```

Use a concept as the app icon (one command; regenerates `src-tauri/icons/*` with `tauri icon`, desktop sizes only, and copies the SVG to `src/assets/app-icon.svg`):

```sh
design/icon-concepts/use.sh ember-eye
```
