# Path of Exile 2 vendor and stash search syntax

What `crates/upgrades/src/vendor.rs` relies on to build the vendor search string, with sources and confidence. Researched 2026-11-30. The string is text the player pastes; only with the opt-in vendor search hotkey (ADR 0010) does exiled paste it for them, once per press.

## Findings

| Rule | Confidence | Source |
|---|---|---|
| The search box takes at most **250 characters**. | High | poe.re / poe2.re (`shared/components/RegexResultBox/RegexResultBox.tsx`, `maxLength ?? 250`, error text "PoE client has a max limit of 250 characters"), used by both games' pages. |
| A double-quoted group is one regular expression; inside it `\|` means "or". | High | poe2.re vendor page (`poe2/src/pages/vendor/VendorResult.ts`: OR groups are emitted as `"a\|b\|c"`). |
| Groups separated by a space must all match ("and"). | High | Same file: AND groups are emitted as `"a" "b"`. |
| Matching is case-insensitive. | High | poe2.re writes lower-case fragments (`i.+mov` for "increased Movement Speed", `y: (n\|m)` for "Rarity: Normal/Magic"). |
| Regex tokens `.`, `+`, `*`, `\d`, `[a-b]`, `(a\|b)`, `^`, `$` work; a literal needs a backslash. | High | poe2.re patterns (`\d+% i.+mov`, `^\+.*ills$`, `m level: (8[2-9]\|9\d)`). |
| The text matched includes the `Item Class:`, `Rarity:` and `Item Level:` lines and the mod lines. | Medium-high | poe2.re filters on `s: bo` (Item Class), `y: m` (Rarity), `m level: ` (Item Level). Not confirmed by GGG documentation. |
| A leading `!` negates a group. | Medium | Known from PoE 1; not used here (it is removed from literal text so a base or mod name can't negate a group by accident). |

GGG does not publish the syntax; the community tools above are the reference, and they are kept current by players using them every league. We use only the parts both games' tools rely on.

## What exiled emits

- One quoted group with the alternatives, then one quoted group per filter: `"movement speed|to fire.*resi|maximum life" "y: (n|m)" "m level: (7[5-9]|[8-9]\d)"`.
- Every literal (base type, mod wording) is lower-cased, with `\ . + * ? ( ) [ ] { } ^ $ |` escaped and `"` and `!` removed.
- Mod wordings are the longest text between the numbers of the stat template ("Adds # to # Fire Damage to Attacks" → `fire damage to attacks`), cut to 30 characters at a word boundary: a shorter substring of a line still matches it.
- Resistances are anchored on the words before the element, so lines like "Damage Penetrates 15% Fire Resistance" do not match: `to fire.*resi` (also "Fire and Cold Resistances"), `(to|and) cold.*resi`, `(to|and) lightning resi`, `to chaos resi`, plus `all elemental resi` for "all Elemental Resistances".
- Item class: `Item Class: Crossbows` is a line of the matched text, so `class: crossbows` (or `class: (crossbows|rings)`) in its own quoted group, ANDed with the alternatives, limits the highlights to the build's classes. The `class: ` prefix anchors on the start of the name: `bows` cannot match `Crossbows`. Class names are the plural English ones the item text uses (`Crossbows`, `Body Armours`, `Rings`). The filter has the highest priority, so the 250-character limit drops alternatives, never it. PoB items have no `Item Class:` line: the class comes from the slot (armour, jewellery) or the base name's words (`Crossbow`, `Quarterstaff`, `Shield`...; maces, swords, axes and shields list both of their classes); a slot whose class is unknown drops the filter with a note. If the filter alone exceeds the limit, no alternative is added either. Not confirmed by GGG; confirm in game.
- Item level ≥ N: `m level: (…)` with ranges up to 99, as poe2.re does.
- Terms are added by priority (movement speed, resistances, life, other defences, attributes, other mods, base types; filters first) while the whole string stays within 250 characters; the rest are listed as "no room", never cut in the middle.

## To confirm in game (1.0 launch day)

- That the `Item Class:` line is part of the searched text and `class: crossbows` highlights crossbows only (a crossbow build must light no wand or spear); the class names of weapons and armour in the 1.0 client.

- Paste each preset in a vendor window and check the highlights (`docs/launch-day.md`).
- If the 1.0 client changes the limit, change `SEARCH_LIMIT` only.
- The vendor search hotkey (ADR 0010): in a vendor window, F6 must open the search box (Ctrl+F), replace its text (Ctrl+A, Ctrl+V) and highlight without Enter; check that the waits in `hotkey::press` (`OPEN_WAIT`, `KEY_GAP`, `PASTE_WAIT`) are enough, and whether the stash's Ctrl+F box takes the same text (not claimed anywhere until checked).
