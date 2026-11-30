# Game client languages, realms and trade sites (PoE 2)

Research for exiled 1.0 (7 languages: English, Português (Brasil), Español, Русский, 简体中文, 日本語, 한국어), done 2026-11-30 against GGG's and its publishers' own sites. Only public, unauthenticated data endpoints were read (`/api/trade2/data/*`), once per list, with an identifiable User-Agent.

## Findings

| Client language | Realm / publisher | Trade site | League ids (`/api/trade2/data/leagues`) | Trade from exiled |
|---|---|---|---|---|
| English | International (GGG) | `www.pathofexile.com/trade2` | `Forbidden Rites`, `Standard`… | `www`, as today |
| Português (Brasil) | International | `br.pathofexile.com/trade2` (localized UI and data) | same as `www` | `www`, by stat id |
| Español | International | `es.pathofexile.com/trade2` | same as `www` | `www`, by stat id |
| Русский | International | `ru.pathofexile.com/trade2` | same ids (`Forbidden Rites`, shown as "Запретные ритуалы") | `www`, by stat id |
| 日本語 | International | `jp.pathofexile.com/trade2` | same as `www` | `www`, by stat id |
| 한국어 | Kakao Games | `poe.kakaogames.com/trade2` (Kakao login required; the old `poe.game.daum.net` no longer resolves) | same ids as the international realm (`Forbidden Rites`, shown as "금단의 의식") | `www`, by stat id (see below) |
| 简体中文 | Tencent (mainland China) | `poe.game.qq.com/trade2` (QQ login required) | its own leagues (`周年庆巅峰挑战`, `奥杜尔秘符`, `永久`…) | **not supported in 1.0** |

Notes:

- `kr.pathofexile.com` exists but serves the English data lists (byte-identical to `www`): Korean text is only on Kakao's site.
- The international site also has `th.`, `de.`, `fr.` subdomains (Thai, German, French) with the same leagues, and `pathofexile.tw` (Traditional Chinese) with its own league ids. They are outside the 1.0 scope; the same pipeline would cover the first three by adding a rules file.
- Every localized site returns the same stat ids as `www` (`explicit.stat_1050105434` is "# to maximum Mana", "# de mana máximo", "# к максимуму маны", "最大マナ #", "최대 마나 #"…): a trade search by stat id is language-neutral. The `static` list (currency, fragments, runes, essences…) shares ids too (`exalted`).
- The `items` lists (bases and uniques) have no ids. Uniques come in the same order in every language (sorted by their English name) with equal counts, except `es` armour (450 vs 452); base lists are in game order but a language can merge two bases that share a localized name (e.g. `br` armour 1093 vs 1100), so they are paired by position only between anchors.
- Same league ids for Kakao suggest Korea shares the international realm's leagues; we did not confirm that Kakao listings appear on `www` (a search needs a Kakao account on Kakao's site). exiled searches `www` by stat id for Korean clients; if the economies turn out to be separate, prices for Korean players come from the international market (said in the UI only if confirmed).
- Tencent runs separate leagues and its own economy; poe2scout and the international trade site do not price it. exiled recognises its text and says so instead of showing wrong prices.

## What the clipboard text looks like in other languages

The trade data gives, per language: rarity words (`filters` → `rarity` options: "Raro", "Редкий", "レア", "희귀", "稀有"), labels for item level, quality, stack size, corrupted and mirrored (`filters`), item categories (singular: "Anel", "Кольцо", "指輪", "반지"), every stat text, and base, unique and currency names.

It does not give the clipboard's own keywords: the header keys ("Rarity:" in the localized client), "Unidentified", "Fractured Item" and the advanced `{ Prefix Modifier "…" (Tier: n) }` headers. Those live in the game's `ClientStrings` table (game files on the patch CDN, `patch-poe2.poecdn.com/<version>/Bundles2/`). The repository already exports game tables for the essences with `npx pathofexile-dat` (MIT, dev-only, no Rust dependency); `cargo xtask item-text --dat fetch` uses it to export `ClientStrings` and `ItemClasses` in English, Portuguese, Spanish, Russian, Japanese and Korean and takes the words by row id (`ItemDisplayStringRarity`, `ItemDisplayStringRare`, `ItemDisplayStringItemLevel`, `ItemPopupCorrupted`, `ModDescriptionLinePrefix`, `ModDescriptionLineTier`...). Checked at game version 0.5.5.10: e.g. Portuguese `Raridade` / `Raro` / `Nível do Item` / `Modificador de Prefixo "{0}"`, Japanese `レアリティ` / `レア` / `プレフィックスモッド「{0}」`, Korean `아이템 희귀도` / `희귀`. The international client has no Simplified Chinese folder. Not in the tables: the simple-text markers ("(implicit)", "(rune)", "(augmented)"), which we assume the client prints in English, and the exact layout of the localized lines; exiled reads unknown markers and headers by structure (`crates/item_parser/src/lang.rs`), and a real capture settles them on launch day.

## Other features and the client language

- The game log (`Client.txt`, `crates/log_watcher`) reads the English client's lines only; other clients write them localized. Level and zone tracking (guide position) needs the English client for now.
- The vendor search string (`crates/upgrades/src/vendor.rs`) uses English item text ("m level:", "y: (n|m)"); with another client language the game's vendor search box matches the localized text, so the string does not work there yet.
- Path of Building exports are in English whatever the client language, so build import is not affected.

## Sources

- `https://{www,br,es,ru,jp,kr,th,de,fr}.pathofexile.com/api/trade2/data/{stats,items,static,filters,leagues}` (GGG, read 2026-11-30).
- `https://poe.kakaogames.com/api/trade2/data/{stats,items,static,filters,leagues}` and `https://poe.kakaogames.com/trade2` (redirects to `/login/kakao`), Kakao Games, read 2026-11-30.
- `https://poe.game.qq.com/api/trade2/data/{stats,items,static,filters,leagues}` and `https://poe.game.qq.com/trade2` (redirects to `/login`), Tencent, read 2026-11-30.
- `https://pathofexile.tw/api/trade2/data/leagues` (Traditional Chinese realm), read 2026-11-30.
- `https://patch-poe2.poecdn.com/0.5.5.10/Bundles2/_.index.bin` (reachable; not used).
