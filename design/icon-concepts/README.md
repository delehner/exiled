# Icon concepts

Three original concepts for the app icon (window, tray and installer). No Grinding Gear Games art, logos, fonts or trademarks. Not wired into the app yet: `src-tauri/icons/` still has the placeholder until one is picked.

| Concept | File | Idea |
|---|---|---|
| 1. Severed ring | `severed-ring.svg` | A gold ring with a shard of ember cast out of it |
| 2. Ember eye | `ember-eye.svg` | A watchful eye with an ember iris and a slit pupil |
| 3. Cast-out shield | `cast-out-shield.svg` | A shield with an "E" whose middle bar is pushed out through the edge |

`comparison.png` shows each at 16, 32, 64 and 256 px (1:1) on dark and light backgrounds, plus the 16 px render zoomed 8x. `png/` has the renders (16 to 1024 px).

Re-render after editing an SVG (`@resvg/resvg-js`, installed in a scratch folder, not in this repo):

```sh
repo="$PWD"
mkdir -p /tmp/resvg && cd /tmp/resvg && npm init -y >/dev/null && npm install @resvg/resvg-js
cp "$repo/design/icon-concepts/render.mjs" . && node render.mjs "$repo/design/icon-concepts"
```

Use a concept as the app icon (one command; regenerates `src-tauri/icons/*` with `tauri icon`, desktop sizes only):

```sh
design/icon-concepts/use.sh ember-eye
```
