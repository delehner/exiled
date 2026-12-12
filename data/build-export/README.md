# Game ids for the Build Planner export

Only `manifest.json` is committed. The file it names holds the ids the Build view's **Export .build** checks against (`crates/build_export/src/data.rs`): gems (`BaseItemTypes` id, name, granted effects), enabled ascendancies, inventories and unique item names, exported from the Path of Exile 2 game files of one patch (`SkillGems`, `GemEffects`, `GrantedEffects`, `BaseItemTypes`, `Ascendancy`, `Inventories`, `Words`) with the pinned `pathofexile-dat` (`xtask/dat/package-lock.json`). The release and data workflows regenerate it, check it against this manifest and publish it to `https://exiledoverlay.com/updates/data/build-export/<file>`; the app downloads it once and uses it only when its SHA-256 matches the manifest compiled into the app. Attribution: [`../NOTICE`](../NOTICE).

## Update to a new game patch

```sh
cargo run -p xtask -- build-export-data --patch <x.y.z.w> --out ~/.cache/exiled/build-export
cargo run -p xtask -- build-export-data --out ~/.cache/exiled/build-export --check
EXILED_BUILD_EXPORT_DATA=$(ls ~/.cache/exiled/build-export/build-export-*.json) \
  EXILED_PASSIVE_TREE=<passive-tree file> cargo test -p build_export -- --include-ignored
```

The first command writes `manifest.json` (commit it); the second must say it matches. Node is needed (`npx pathofexile-dat` reads GGG's patch CDN).

## Use it in a dev build

Copy the generated file into the app cache dir (`%LOCALAPPDATA%\com.delehner.exiled\data\build-export\`) before it is published; the app checks its hash the same way.
