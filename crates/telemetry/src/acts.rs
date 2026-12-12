//! Campaign act of a zone by the name the game log shows (change `usage-telemetry`).
//!
//! Generated from the RePoE PoE 2 export (`world_areas.json`, field `act`, game data
//! belonging to GGG; see `data/NOTICE`): the areas whose id starts `G1_` to `G6_` (PoE 2
//! 1.0 adds Acts 5 and 6), `P1_` to `P9_` (the Early Access interludes, act 6 in that
//! export; kept while the 1.0 export may still list them) or the same with `C_` (cruel),
//! without the world maps; names shared by two acts are left out. A zone not listed has no
//! act. Regenerate with
//! `jq -r 'to_entries[] | select(.key|test("^(C_)?(G[1-6]|P[1-9])_") and (.key|contains("WorldMap")|not)) | [.value.name,.value.act] | @tsv'`
//! on the export, lowercase the names, drop duplicates with two acts, sort. The table below
//! is still the Early Access one: no Act 5/6 zone of 1.0 yet (regenerate when the 1.0
//! export is out; until then those zones have no act).

/// `(lowercase zone name, act)`, sorted by name.
const ZONES: &[(&str, u8)] = &[
    ("[dnt-unused] precursor forge", 4),
    ("[dnt-unused] vahi loa", 4),
    ("[dnt] river barrens", 6),
    ("[dnt] ship", 4),
    ("abandoned prison", 4),
    ("aggorat", 3),
    ("apex of filth", 3),
    ("arastas", 4),
    ("ashen forest", 6),
    ("brinerot cove", 4),
    ("buried shrines", 2),
    ("cemetery of the eternals", 1),
    ("chimeral wetlands", 3),
    ("clearfell", 1),
    ("clearfell encampment", 1),
    ("deshar", 2),
    ("dreadnought", 2),
    ("etched ravine", 6),
    ("eye of hinekora", 4),
    ("freythorn", 1),
    ("glacial tarn", 6),
    ("halls of the dead", 4),
    ("heart of the tribe", 4),
    ("holten", 6),
    ("holten estate", 6),
    ("howling caves", 6),
    ("hunting grounds", 1),
    ("infested barrens", 3),
    ("isle of decay", 4),
    ("isle of kin", 4),
    ("jiquani's machinarium", 3),
    ("jiquani's sanctum", 3),
    ("journey's end", 4),
    ("jungle ruins", 3),
    ("kedge bay", 4),
    ("keth", 2),
    ("kingsmarch", 4),
    ("kriar peaks", 6),
    ("kriar village", 6),
    ("library of kamasa", 3),
    ("mastodon badlands", 2),
    ("mausoleum of the praetor", 1),
    ("mawdun mine", 2),
    ("mawdun quarry", 2),
    ("mud burrow", 1),
    ("ngakanu", 4),
    ("ogham farmlands", 1),
    ("ogham manor", 1),
    ("ogham village", 1),
    ("path of mourning", 2),
    ("plunder's point", 4),
    ("pools of khatal", 6),
    ("qimah", 6),
    ("qimah reservoir", 6),
    ("root hollow", 1),
    ("sandswept marsh", 3),
    ("scorched farmlands", 6),
    ("sel khari sanctuary", 6),
    ("shrike island", 4),
    ("singing caverns", 4),
    ("solitary confinement", 4),
    ("stones of serle", 6),
    ("temple of kopec", 3),
    ("the ardura caravan", 2),
    ("the azak bog", 3),
    ("the black chambers", 3),
    ("the blackwood", 6),
    ("the bone pits", 2),
    ("the cuachic vault", 6),
    ("the dreadnought's wake", 2),
    ("the drowned city", 3),
    ("the excavation", 4),
    ("the galai gates", 6),
    ("the glade", 6),
    ("the grelwood", 1),
    ("the grim tangle", 1),
    ("the halani gates", 2),
    ("the khari bazaar", 6),
    ("the khari crossing", 6),
    ("the lost city", 2),
    ("the manor ramparts", 1),
    ("the matlan waterways", 3),
    ("the molten vault", 3),
    ("the red vale", 1),
    ("the refuge", 6),
    ("the riverbank", 1),
    ("the spires of deshar", 2),
    ("the temple of chaos", 3),
    ("the titan grotto", 2),
    ("the trial of chaos", 3),
    ("the venom crypts", 3),
    ("tomb of the consort", 1),
    ("traitor's passage", 2),
    ("trial of the ancestors", 4),
    ("trial of the sekhemas", 2),
    ("utzaal", 3),
    ("valley of the titans", 2),
    ("vastiri outskirts", 2),
    ("volcanic warrens", 4),
    ("whakapanu island", 4),
    ("wolvenhold", 6),
    ("ziggurat encampment", 3),
];

/// The act of the zone the log named, when the data has it.
pub fn act_of(area: &str) -> Option<u8> {
    let name = area.trim().to_lowercase();
    ZONES
        .binary_search_by(|(n, _)| (*n).cmp(name.as_str()))
        .ok()
        .map(|i| ZONES[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_zones_have_their_act_from_the_data() {
        assert_eq!(act_of("Clearfell"), Some(1));
        assert_eq!(act_of("  clearfell encampment "), Some(1));
        assert_eq!(act_of("Mud Burrow"), Some(1));
        assert_eq!(act_of("Hideout"), None);
        assert_eq!(act_of("Some Map Nobody Knows"), None);
    }

    /// The regeneration filter takes PoE 2 1.0's Acts 5 and 6 (`G5_`, `G6_`) and keeps the
    /// interludes' `P9_`; a zone of 1.0 not in the table yet has no act (never a panic).
    #[test]
    fn acts_5_and_6_of_1_0_are_in_the_filter() {
        let doc = include_str!("acts.rs");
        assert!(doc.contains(r#"test("^(C_)?(G[1-6]|P[1-9])_")"#));
        assert_eq!(act_of("A Zone Of Act Five"), None);
        assert_eq!(act_of(""), None);
    }

    #[test]
    fn the_table_is_sorted_for_the_binary_search() {
        assert!(ZONES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(
            ZONES
                .iter()
                .all(|(n, a)| *n == n.to_lowercase() && (1..=6).contains(a))
        );
    }
}
