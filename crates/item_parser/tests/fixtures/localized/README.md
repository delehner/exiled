# Localized item text fixtures

Synthetic. No real capture from a non-English client was available when these were written
(2026-11-30); replace them with real Ctrl+C / Ctrl+Alt+C captures on launch day
(`docs/launch-day.md`).

- `<code>.dictionary.json`: a small subset of the dictionary `cargo xtask item-text --dat`
  builds for that language (rarity words, labels, a few names, classes and stats), copied
  from the generated file.
- `<code>_*.txt`: item texts assembled only from authoritative strings:
  - header keys, rarity words, "Item Level", "Stack Size", the requirements line and the
    `{ Prefix Modifier "..." (Tier: n) }` headers come from the game's own `ClientStrings`
    table of that language (game version 0.5.5.10, exported from GGG's patch CDN with
    `pathofexile-dat`), by row id (`ItemDisplayStringClass`, `ItemDisplayStringRarity`,
    `ModDescriptionLinePrefix`, `ModDescriptionLineTier`...); item class values from its
    `ItemClasses` table;
  - base names, currency names and mod lines come from the official trade site of that
    client (`/api/trade2/data/{items,static,stats}`, fetched 2026-11-30);
  - what we could not confirm: the `(implicit)` marker is kept in English (the game's
    string tables have no such word, so we assume the client prints it as is), the spacing
    and punctuation around the localized headers (we print `{ <text> }` like the English
    client), and the requirements line layout. `*_unknown_headers.txt` replaces the
    headers with `{ ? "x" }` to exercise the structural fallback;
  - rare names ("Grim Coil") and affix names ("Heated") are left in English.
- `zh-CN_*`: Tencent client, recognised only to be refused (`UnsupportedLanguage`). The
  international client has no Simplified Chinese strings, so its keys come from the trade
  site of the Tencent realm.
