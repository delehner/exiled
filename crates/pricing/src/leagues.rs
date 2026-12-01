//! The league list: poe.ninja's economy leagues merged with poe2scout's, for the league
//! picker and for the blank League setting. poe.ninja lists every league running now
//! (two challenge leagues at once, their HC variants, Standard, Hardcore); poe2scout may
//! name only some of them, and adds past leagues. Without poe.ninja, poe2scout's list alone.

use crate::scout;

/// One league of the merged list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    pub name: String,
    /// Running now and not permanent: listed by poe.ninja's economy, or marked current by
    /// poe2scout. Standard and Hardcore never are.
    pub current: bool,
}

/// Whether `name` is a hardcore variant of a league (prefixed "HC ", or Hardcore itself).
fn is_hardcore(name: &str) -> bool {
    name.eq_ignore_ascii_case("hardcore") || name.to_ascii_lowercase().starts_with("hc ")
}

/// Standard and Hardcore, which never end.
fn is_permanent(name: &str) -> bool {
    name.eq_ignore_ascii_case("standard") || name.eq_ignore_ascii_case("hardcore")
}

/// poe.ninja's economy leagues (`ninja`) first, then poe2scout's (`scout`), deduplicated by
/// name (case-insensitive; the first spelling is kept). Order: current softcore leagues,
/// current hardcore ones, Standard and Hardcore, then past leagues, each in source order.
pub(crate) fn merge(ninja: Option<&[String]>, scout: Option<&[scout::League]>) -> Vec<Listed> {
    let mut list: Vec<Listed> = Vec::new();
    let named = ninja
        .unwrap_or_default()
        .iter()
        .map(|name| (name.as_str(), true))
        .chain(
            scout
                .unwrap_or_default()
                .iter()
                .map(|l| (l.value.as_str(), l.is_current)),
        );
    for (name, current) in named {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let current = current && !is_permanent(name);
        match list.iter_mut().find(|l| l.name.eq_ignore_ascii_case(name)) {
            Some(listed) => listed.current |= current,
            None => list.push(Listed {
                name: name.to_owned(),
                current,
            }),
        }
    }
    list.sort_by_key(|l| match (l.current, is_hardcore(&l.name)) {
        (true, false) => 0,
        (true, true) => 1,
        (false, _) if is_permanent(&l.name) => 2,
        (false, _) => 3,
    });
    list
}

/// The league to use when the player set none: the only current softcore league (else the
/// only current one). With two leagues running at once there is no way to know which one
/// the player is in, so nothing is guessed: `None`, and the player picks it in Settings.
pub(crate) fn default_league(list: &[Listed]) -> Option<&str> {
    let current: Vec<&Listed> = list.iter().filter(|l| l.current).collect();
    let softcore: Vec<&&Listed> = current.iter().filter(|l| !is_hardcore(&l.name)).collect();
    match (softcore.as_slice(), current.as_slice()) {
        ([one], _) => Some(one.name.as_str()),
        ([], [one]) => Some(one.name.as_str()),
        _ => None,
    }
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

    #[test]
    fn both_running_leagues_come_from_poe_ninja_even_when_poe2scout_names_one() {
        let scout = vec![
            league("Dawn of the Hunt", false),
            league("Runes of Aldur", true),
            league("HC Runes of Aldur", true),
            league("Standard", false),
        ];
        let list = merge(Some(&ninja()), Some(&scout));
        assert_eq!(
            names(&list),
            vec![
                ("Forbidden Rites", true),
                ("Runes of Aldur", true),
                ("HC Forbidden Rites", true),
                ("HC Runes of Aldur", true),
                ("Standard", false),
                ("Hardcore", false),
                ("Dawn of the Hunt", false),
            ]
        );
        assert_eq!(default_league(&list), None, "two leagues running");
    }

    #[test]
    fn without_poe_ninja_poe2scout_alone() {
        let scout = vec![
            league("Old", false),
            league("HC New", true),
            league("New", true),
        ];
        let list = merge(None, Some(&scout));
        assert_eq!(
            names(&list),
            vec![("New", true), ("HC New", true), ("Old", false)]
        );
        assert_eq!(default_league(&list), Some("New"));
        assert!(merge(None, None).is_empty());
    }

    #[test]
    fn duplicates_keep_the_first_spelling_and_any_current_mark() {
        let ninja = vec!["New".to_string(), "standard".to_string()];
        let scout = vec![
            league("NEW", false),
            league("Standard", true),
            league("Next", true),
        ];
        let list = merge(Some(&ninja), Some(&scout));
        assert_eq!(
            names(&list),
            vec![("New", true), ("Next", true), ("standard", false)]
        );
    }

    #[test]
    fn two_leagues_running_are_never_guessed() {
        let two = vec![
            league("Forbidden Rites", true),
            league("HC Forbidden Rites", true),
            league("Runes of Aldur", true),
            league("HC Runes of Aldur", true),
            league("Standard", false),
        ];
        assert!(default_league(&merge(None, Some(&two))).is_none());
    }

    #[test]
    fn the_one_softcore_current_league_is_the_default() {
        let one = vec![
            league("HC New", true),
            league("New", true),
            league("Old", false),
        ];
        assert_eq!(default_league(&merge(None, Some(&one))), Some("New"));
        assert!(default_league(&merge(None, Some(&[league("Old", false)]))).is_none());
        let only_hc = vec![league("HC New", true), league("Standard", false)];
        assert_eq!(default_league(&merge(None, Some(&only_hc))), Some("HC New"));
        let ninja_one = vec!["New".into(), "HC New".into(), "Standard".into()];
        assert_eq!(default_league(&merge(Some(&ninja_one), None)), Some("New"));
    }
}
