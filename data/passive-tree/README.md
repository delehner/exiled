# Passive tree data (build guide)

Only `manifest.json` is committed. The data file it names is generated from Grinding Gear Games' official export ([`grindinggear/poe2-skilltree-export`](https://github.com/grindinggear/poe2-skilltree-export)), published by the release workflow to `https://exiled.denilsonlehner.com/updates/data/passive-tree/<file>`, and downloaded by the app the first time the guide opens. The app uses it only when its SHA-256 matches this manifest (compiled into the app). Research, license and alternatives: [`docs/research/passive-tree-data.md`](../../docs/research/passive-tree-data.md). Attribution: [`../NOTICE`](../NOTICE).

## Update to a new game version

```sh
COMMIT=<commit of grindinggear/poe2-skilltree-export>   # e.g. the "1.0.0" commit
curl -sSfLo ~/.cache/exiled/data.json \
  "https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/${COMMIT}/data.json"
cargo run -p guide --bin gen-passive-tree -- --input ~/.cache/exiled/data.json \
  --game-version <x.y.z> --commit "${COMMIT}" --out-dir data/passive-tree
EXILED_PASSIVE_TREE=$(ls data/passive-tree/passive-tree-*.json) cargo test -p guide -- --include-ignored
```

Commit `manifest.json` only (the generated file is ignored by git). The next release, or a run of **App: Data** (`.github/workflows/data.yml`) on `main`, publishes the new file; apps built before keep using the file their manifest names.

## Use it in a dev build

Copy the generated file into the app cache dir (`%LOCALAPPDATA%\com.delehner.exiled\data\passive-tree\` on Windows, see `app_cache_dir` in Tauri) before it is published; the app checks its hash the same way.
