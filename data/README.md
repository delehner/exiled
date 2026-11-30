# data

League-versioned game data: bases, mods, tiers, estimated mod weights and crafting rules (JSON/TOML). Nothing here yet.

Rules: crafting logic lives here, not in code; every file states its source and league; mod weights are community estimates and the UI must show them as ranges.

Format: the `Dataset` JSON read by `crates/crafting` (`crates/crafting/src/data.rs`, `schema_version` 1); a synthetic example is `crates/crafting/tests/fixtures/synthetic.json`. Optional `weights.json` (our own observed weights) follows `WeightsFile` in `crates/crafting/src/weights.rs`.
