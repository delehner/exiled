# Localized item text fixtures

Made up. Nothing here comes from Grinding Gear Games' data: the dictionaries the app uses
are game data and never enter git (`CLAUDE.md`, `data/README.md`).

- `<code>.dictionary.json`: hand-made dictionaries with the structure `cargo xtask
  item-text` writes, filled with invented words in the script of that language (Latin,
  Cyrillic, kana and kanji, hangul). The English side (`"Sapphire Ring"`, `"+# to maximum
  Life"`) is what the parser maps to.
- `<code>_*.txt`: item texts written with those invented words, laid out like the clipboard
  text of that client: header keys and values, a requirements line, `Item Level`, an
  implicit marked `(implicit)` (assumed to stay English in every client, not confirmed),
  advanced `{ <prefix word> "<affix>" (<tier word>: n) }` headers with the punctuation each
  client uses, and `*_unknown_headers.txt` with `{ ? "x" }` headers to exercise the
  structural fallback. Rare and affix names ("Grim Coil", "Heated") stay English.
- pt-BR and es share their rarity words on purpose, as the real clients do, so the parser
  must tell them apart by the lines it knows.
- `zh-CN_*`: Tencent client, recognised only to be refused (`UnsupportedLanguage`).

The real dictionaries are checked by an ignored test that writes its own text from each
generated file: `EXILED_ITEM_TEXT=<dir of cargo xtask item-text --out> cargo test -p
item_parser --test localized -- --ignored`. Replace these fixtures' layout with real
captures from each client on launch day (`docs/launch-day.md`).
