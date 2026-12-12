//! The league list, for the league picker and for the blank League setting. The trade
//! site's own list (`/api/trade2/data/leagues`: the ids a search takes, only leagues
//! running now plus Standard and Hardcore) comes first; poe.ninja's economy leagues and
//! poe2scout's running ones are merged in as fallbacks. Past leagues, SSF and private
//! leagues are left out (trade has no SSF, and a past league is Standard now). With no
//! source at all, the last list saved to disk.

use crate::scout;

/// One league of the merged list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    pub name: String,
    /// Running now and not permanent: listed by the trade site or poe.ninja's economy, or
    /// marked current by poe2scout. Standard and Hardcore never are.
    pub current: bool,
    /// poe2scout itself marks it current (used when the trade site did not answer).
    pub scout_current: bool,
    /// Listed by the trade site's own league list (its order: the newest first).
    pub from_trade: bool,
}

/// Whether `name` is a hardcore variant of a league (prefixed "HC ", or Hardcore itself).
pub(crate) fn is_hardcore(name: &str) -> bool {
    name.eq_ignore_ascii_case("hardcore") || name.to_ascii_lowercase().starts_with("hc ")
}

/// Standard and Hardcore, which never end.
fn is_permanent(name: &str) -> bool {
    name.eq_ignore_ascii_case("standard") || name.eq_ignore_ascii_case("hardcore")
}

/// A league the picker never lists: Solo Self-Found (the word "SSF"; trade has none) or a
/// private league (its id ends in "(PL<number>)").
pub(crate) fn is_excluded(name: &str) -> bool {
    let ssf = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("ssf"));
    let private = name
        .trim_end()
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once('('))
        .is_some_and(|(_, tag)| {
            tag.len() > 2
                && tag[..2].eq_ignore_ascii_case("pl")
                && tag[2..].bytes().all(|b| b.is_ascii_digit())
        });
    ssf || private
}

/// The sources of the list, the first spelling of a name winning.
#[derive(Default, Clone, Copy)]
pub(crate) struct Sources<'a> {
    /// The trade site's league ids (all running or permanent).
    pub trade: Option<&'a [String]>,
    /// poe.ninja's economy leagues (all running or permanent).
    pub ninja: Option<&'a [String]>,
    /// poe2scout's leagues, with its own current mark.
    pub scout: Option<&'a [scout::League]>,
    /// The last list saved, used only when no other source answered.
    pub saved: Option<&'a [String]>,
}

/// The merged list, deduplicated by name (case-insensitive). Order: running softcore
/// leagues, running hardcore ones, Standard, Hardcore, each in source order. Past leagues,
/// SSF and private leagues are left out.
pub(crate) fn merge(sources: Sources<'_>) -> Vec<Listed> {
    let running = |names: Option<&'_ [String]>| {
        names
            .unwrap_or_default()
            .iter()
            .map(|name| (name.clone(), true, false, false))
            .collect::<Vec<_>>()
    };
    let mut named: Vec<_> = running(sources.trade)
        .into_iter()
        .map(|(name, current, scout, _)| (name, current, scout, true))
        .collect();
    named.extend(running(sources.ninja));
    named.extend(
        sources
            .scout
            .unwrap_or_default()
            .iter()
            .map(|l| (l.value.clone(), l.is_current, l.is_current, false)),
    );
    if named.is_empty() {
        named = running(sources.saved);
    }
    let mut list: Vec<Listed> = Vec::new();
    for (name, current, by_scout, by_trade) in named {
        let name = name.trim();
        if name.is_empty() || is_excluded(name) {
            continue;
        }
        let current = current && !is_permanent(name);
        let by_scout = by_scout && current;
        match list.iter_mut().find(|l| l.name.eq_ignore_ascii_case(name)) {
            Some(listed) => {
                listed.current |= current;
                listed.scout_current |= by_scout;
                listed.from_trade |= by_trade;
            }
            None => list.push(Listed {
                name: name.to_owned(),
                current,
                scout_current: by_scout,
                from_trade: by_trade,
            }),
        }
    }
    list.retain(|l| l.current || is_permanent(&l.name));
    list.sort_by_key(|l| match (l.current, is_hardcore(&l.name)) {
        (true, false) => 0,
        (true, true) => 1,
        (false, true) => 3,
        (false, false) => 2,
    });
    list
}

/// The league to use when the player set none, never `None` while the list has a league.
/// PoE 2 1.0 keeps the Early Access league playable beside the new one, so two softcore
/// leagues look current, and on launch day poe2scout may still mark the old one current.
/// So: when the trade site answered, only its list counts: its first running softcore
/// league (it lists the newest first), else Standard (it lists only Standard and Hardcore
/// before a league opens: a stale poe2scout mark never wins over that). Only when the trade
/// site did not answer: the softcore league poe2scout marks current, else the first running
/// softcore league of the other sources, else Standard. Then a hardcore league (the
/// Settings view says so: [`is_hardcore`]); else the first listed. SSF and private leagues are never listed (see
/// [`merge`]). A league the player set in Settings always wins over this.
pub(crate) fn default_league(list: &[Listed]) -> Option<&str> {
    // With the trade site's answer, the other sources' "running" marks are ignored.
    let trade_answered = list.iter().any(|l| l.from_trade);
    let counts = |l: &&Listed| !trade_answered || l.from_trade;
    let softcore = |l: &&Listed| l.current && !is_hardcore(&l.name) && counts(l);
    list.iter()
        .filter(softcore)
        .find(|l| trade_answered || l.scout_current)
        .or_else(|| list.iter().find(softcore))
        .or_else(|| {
            list.iter()
                .find(|l| l.name.eq_ignore_ascii_case("standard"))
        })
        .or_else(|| list.iter().filter(counts).find(|l| l.current))
        .or_else(|| list.first())
        .map(|l| l.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn league(name: &str, current: bool) -> scout::League {
        scout::League {
            value: name.into(),
            is_current: current,
            divine_price: None,
            base_currency_text: None,
            default_currency: None,
        }
    }

    fn names(list: &[Listed]) -> Vec<(&str, bool)> {
        list.iter().map(|l| (l.name.as_str(), l.current)).collect()
    }

    fn ninja() -> Vec<String> {
        crate::ninja::parse_leagues(include_bytes!("fixtures/ninja_index_state.json")).unwrap()
    }

    fn trade() -> Vec<String> {
        [
            "Conquerors of Wraeclast",
            "HC Conquerors of Wraeclast",
            "Old League",
            "HC Old League",
            "Standard",
            "Hardcore",
        ]
        .map(String::from)
        .to_vec()
    }

    fn of(
        trade: Option<&[String]>,
        ninja: Option<&[String]>,
        scout: Option<&[scout::League]>,
    ) -> Vec<Listed> {
        merge(Sources {
            trade,
            ninja,
            scout,
            saved: None,
        })
    }

    const EVERY_LEAGUE: [(&str, bool); 6] = [
        ("Conquerors of Wraeclast", true),
        ("Old League", true),
        ("HC Conquerors of Wraeclast", true),
        ("HC Old League", true),
        ("Standard", false),
        ("Hardcore", false),
    ];

    #[test]
    fn the_trade_list_alone_gives_every_league_in_picker_order() {
        let list = of(Some(&trade()), None, None);
        assert_eq!(names(&list), EVERY_LEAGUE.to_vec());
        assert_eq!(
            default_league(&list),
            Some("Conquerors of Wraeclast"),
            "two leagues running: the trade site's first (newest)"
        );
    }

    #[test]
    fn sources_merge_without_repeats_and_past_leagues_drop_out() {
        let scout = vec![
            league("Past League", false),
            league("old league", true),
            league("HC Old League", true),
            league("Standard", false),
        ];
        let list = of(Some(&trade()), Some(&ninja()), Some(&scout));
        assert_eq!(
            names(&list),
            EVERY_LEAGUE.to_vec(),
            "the trade spelling wins"
        );
        // A source that lags behind still gets the full list from the others.
        let list = of(None, Some(&ninja()), Some(&scout));
        assert_eq!(names(&list), EVERY_LEAGUE.to_vec());
        let list = of(None, None, Some(&scout));
        assert_eq!(
            names(&list),
            vec![
                ("old league", true),
                ("HC Old League", true),
                ("Standard", false)
            ]
        );
    }

    #[test]
    fn ssf_and_private_leagues_are_never_listed() {
        let names_in = [
            "SSF Conquerors of Wraeclast",
            "HC SSF Conquerors of Wraeclast",
            "Solo (PL1234)",
            "Conquerors of Wraeclast",
        ]
        .map(String::from);
        let list = of(Some(&names_in), None, None);
        assert_eq!(names(&list), vec![("Conquerors of Wraeclast", true)]);
        assert!(is_excluded("ssf standard") && is_excluded("Race (pl99)"));
        assert!(!is_excluded("Classic") && !is_excluded("Splash (PLAY)") && !is_excluded("Lessf"));
    }

    #[test]
    fn the_saved_list_is_used_only_when_no_source_answered() {
        let saved = vec!["Old Saved".to_string(), "Standard".to_string()];
        let list = merge(Sources {
            saved: Some(&saved),
            ..Sources::default()
        });
        assert_eq!(names(&list), vec![("Old Saved", true), ("Standard", false)]);
        let list = merge(Sources {
            trade: Some(&trade()),
            saved: Some(&saved),
            ..Sources::default()
        });
        assert_eq!(names(&list), EVERY_LEAGUE.to_vec());
        assert!(merge(Sources::default()).is_empty());
    }

    #[test]
    fn without_poe_ninja_poe2scout_alone() {
        let scout = vec![
            league("Old", false),
            league("HC New", true),
            league("New", true),
        ];
        let list = of(None, None, Some(&scout));
        assert_eq!(names(&list), vec![("New", true), ("HC New", true)]);
        assert_eq!(default_league(&list), Some("New"));
    }

    #[test]
    fn duplicates_keep_the_first_spelling_and_any_current_mark() {
        let ninja = vec!["New".to_string(), "standard".to_string()];
        let scout = vec![
            league("NEW", false),
            league("Standard", true),
            league("Next", true),
            league("Hardcore", true),
        ];
        let list = of(None, Some(&ninja), Some(&scout));
        assert_eq!(
            names(&list),
            vec![
                ("New", true),
                ("Next", true),
                ("standard", false),
                ("Hardcore", false)
            ]
        );
    }

    #[test]
    fn two_leagues_running_prefer_the_trade_sites_newest() {
        // The Early Access league stays playable beside the new one: both look current.
        let trade = [
            "Conquerors of Wraeclast",
            "HC Conquerors of Wraeclast",
            "Rise of the Abyssal",
            "HC Rise of the Abyssal",
            "Standard",
            "Hardcore",
        ]
        .map(String::from);
        let scout = vec![
            league("Rise of the Abyssal", false),
            league("Conquerors of Wraeclast", true),
            league("HC Conquerors of Wraeclast", true),
            league("Standard", false),
        ];
        let list = of(Some(&trade), None, Some(&scout));
        assert_eq!(default_league(&list), Some("Conquerors of Wraeclast"));
        // Launch day: poe2scout still marks the Early Access league, the trade site lists
        // 1.0's first. The trade site wins; never the old league's prices.
        let scout = vec![league("Rise of the Abyssal", true)];
        let list = of(Some(&trade), None, Some(&scout));
        assert_eq!(default_league(&list), Some("Conquerors of Wraeclast"));
        // Trade unreachable: poe2scout's mark breaks the tie over poe.ninja's order.
        let ninja = trade.to_vec();
        let list = of(None, Some(&ninja), Some(&scout));
        assert_eq!(default_league(&list), Some("Rise of the Abyssal"));
        // poe2scout down: the trade site's first running softcore league (the newest).
        let list = of(Some(&trade), None, None);
        assert_eq!(default_league(&list), Some("Conquerors of Wraeclast"));
        // poe2scout alone, marking both: its first.
        let two = vec![
            league("Conquerors of Wraeclast", true),
            league("HC Conquerors of Wraeclast", true),
            league("Old League", true),
            league("HC Old League", true),
            league("Standard", false),
        ];
        assert_eq!(
            default_league(&of(None, None, Some(&two))),
            Some("Conquerors of Wraeclast")
        );
    }

    #[test]
    fn only_standard_and_hardcore_on_trade_fall_back_to_standard() {
        // The real answer of /api/trade2/data/leagues before 1.0's league opens.
        let trade = ["Standard", "Hardcore"].map(String::from);
        let list = of(Some(&trade), None, None);
        assert_eq!(names(&list), vec![("Standard", false), ("Hardcore", false)]);
        assert_eq!(default_league(&list), Some("Standard"));
        let list = of(Some(&["Hardcore".to_string()]), None, None);
        assert_eq!(default_league(&list), Some("Hardcore"), "never None");
        assert!(
            is_hardcore("Hardcore"),
            "the Settings view says it is hardcore"
        );
        assert_eq!(default_league(&[]), None, "only with no league at all");
    }

    #[test]
    fn before_the_league_opens_a_stale_poe2scout_mark_never_beats_standard() {
        // Today's trade answer, with poe2scout still marking the Early Access league.
        let trade = ["Standard", "Hardcore"].map(String::from);
        let scout = vec![
            league("Rise of the Abyssal", true),
            league("HC Rise of the Abyssal", true),
            league("Standard", false),
        ];
        let list = of(Some(&trade), None, Some(&scout));
        assert_eq!(default_league(&list), Some("Standard"));
        // poe.ninja listing it too changes nothing while the trade site answered.
        let ninja = vec!["Rise of the Abyssal".to_string()];
        let list = of(Some(&trade), Some(&ninja), Some(&scout));
        assert_eq!(default_league(&list), Some("Standard"));
        // Trade unreachable: poe2scout's mark is all there is.
        let list = of(None, None, Some(&scout));
        assert_eq!(default_league(&list), Some("Rise of the Abyssal"));
    }

    #[test]
    fn ssf_hardcore_and_standard_are_never_preferred_over_a_running_league() {
        let trade = ["HC New", "SSF New", "Standard", "New", "Hardcore"].map(String::from);
        assert_eq!(default_league(&of(Some(&trade), None, None)), Some("New"));
    }

    #[test]
    fn the_one_softcore_current_league_is_the_default() {
        let one = vec![
            league("HC New", true),
            league("New", true),
            league("Old", false),
        ];
        assert_eq!(default_league(&of(None, None, Some(&one))), Some("New"));
        assert!(default_league(&of(None, None, Some(&[league("Old", false)]))).is_none());
        let old_and_standard = vec![league("Old", false), league("Standard", false)];
        assert_eq!(
            default_league(&of(None, None, Some(&old_and_standard))),
            Some("Standard")
        );
        // Never a hardcore league while Standard is there.
        let only_hc = vec![league("HC New", true), league("Standard", false)];
        assert_eq!(
            default_league(&of(None, None, Some(&only_hc))),
            Some("Standard")
        );
        // Standard missing: the hardcore league, flagged in Settings (`is_hardcore`).
        let only_hc = vec![league("HC New", true)];
        assert_eq!(
            default_league(&of(None, None, Some(&only_hc))),
            Some("HC New")
        );
        let ninja_one = vec!["New".into(), "HC New".into(), "Standard".into()];
        assert_eq!(
            default_league(&of(None, Some(&ninja_one), None)),
            Some("New")
        );
        let trade_one = vec![
            "New".into(),
            "HC New".into(),
            "Standard".into(),
            "Hardcore".into(),
        ];
        assert_eq!(
            default_league(&of(Some(&trade_one), None, None)),
            Some("New")
        );
    }
}
