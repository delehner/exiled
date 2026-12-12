# Active guide data

`campaign.json` (the campaign route) and `maps.json` (endgame maps and content areas) feed
the active guide (`crates/guide/src/active/data.rs`, changes `active-guide` and
`guide-full-highlights`). Both are compiled in.

## What is in them

- Area, boss, NPC and item **names** are the game's (the log writes area names; we need
  them to match). Everything else is **written by us**, in our own short words: no game text,
  no wiki prose, no art.
- `highlights` (version 2): every zone, map and content area lists what is worth knowing
  there. Each entry has a unique `id` (`<area-slug>:<kind>[-n]`, `map-…`, `content-…`; marks
  are kept by id), a `kind` (`boss`, `quest`, `item`, `reward`, `trial`, `waypoint`, `exit`,
  `side`, `npc`, `loot`, `mechanic`, `danger`, `layout`, `content`), a `priority` (1 = most
  important, 5 = least), `text` per overlay language, an optional `to` (the zone an exit or
  side zone leads to: done once entered) and `verify: true` for a fact still to check.
- Languages: `en` and `pt-BR` always (by hand). The templated lines (boss, quest item, talk,
  reward NPC, waypoint, exit, side zone, trial, map boss and layout, map tips) also have
  `es`, `ru`, `zh-CN`, `ja` and `ko` (machine-assisted); the hand-written ones fall back to
  `en` in those languages until translated.
- `verify: true`: written from memory or from a single source; check it in game on launch
  day and drop the flag (or fix the line). `crates/guide/src/active/data.rs` tests that every
  place has highlights, texts are short and not empty, ids are unique and kinds are known.

## Sources

Facts were checked against these (read, never copied):

- [poe2wiki.net](https://www.poe2wiki.net/) — area pages (connections, points of interest,
  bosses), [List of quest rewards](https://www.poe2wiki.net/wiki/List_of_quest_rewards).
- [poe2db.tw](https://poe2db.tw/) — area and boss lists.
- [Path of Exile 2 patch notes](https://www.pathofexile.com/forum/view-forum/patch-notes) —
  reward changes (Candlemass, interludes).
- Community reward checklists, cross-checked with the above:
  [Maxroll](https://maxroll.gg/poe2/getting-started/permanent-stats-from-campaign),
  [Boostmatch 0.5 checklist](https://boostmatch.gg/blog/poe-2/articles/poe-2-0-5-campaign-checklist-all-rewards-skill-points).
- The RePoE export of the game's area list (waypoints, connections), as for version 1.
- Acts 5 and 6 of 1.0 (2026-12-11): the poe2db.tw area pages
  ([Act 5](https://poe2db.tw/us/Act_5), [Act 6](https://poe2db.tw/us/Act_6) and each area's
  page: id, waypoint, connections, boss, the Thrax weapon set points) and the 1.0 patch notes
  (24 areas in Acts 5 and 6, interludes removed). Single source on launch day: every Act 5/6
  highlight is `verify: true`. Not in the data yet: quest rewards whose zone the sources do
  not name (Book of Specialisation from "Dear Veronica", level 14 uncut skill gem from
  "The Blighted") and the Act 6 quest rewards; the Conquerors league areas of Act 5.
