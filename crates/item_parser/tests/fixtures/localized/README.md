# Localized item text fixtures

Synthetic. No real capture from a non-English client was available when these were written
(2026-11-30); replace them with real Ctrl+C / Ctrl+Alt+C captures on launch day
(`docs/launch-day.md`).

- `<code>.dictionary.json`: a small subset of the dictionary `cargo xtask item-text` builds
  for that language (rarity words, labels, a few names, classes and stats), copied from the
  generated file. Every string comes from the official trade site of that client
  (`/api/trade2/data/{stats,items,static,filters}`, fetched 2026-11-30).
- `<code>_*.txt`: item texts assembled only from those strings:
  - the header keys are the trade site's filter labels ("Raridade do Item"), **not** the
    clipboard's keys, which we have not confirmed; the parser reads the header by
    structure, so the keys do not matter;
  - `(marker)` stands for the localized "(implicit)" marker and `{ ? ... }` for the
    localized advanced headers, whose wording we have not confirmed: both exercise the
    structural fallback (unknown marker or header);
  - rare names ("Grim Coil") are left in English, as rare names are not translated data.
- `zh-CN_*`: Tencent client, recognised only to be refused (`UnsupportedLanguage`).
