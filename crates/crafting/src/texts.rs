//! The planner's English texts as codes for the overlay's language (`rust.<code>` in
//! `src/lib/i18n`). Strategy names, modelling notes, skip reasons, target notes and the
//! policy guide are built in English where they are made; [`coded`] finds the template a
//! text was made from and returns its code and values, so the English stays the single
//! source of the wording and a text with no template still shows (in English).
//!
//! `{name}` captures a value; `{name@group}` captures a part that is itself coded with
//! `group`'s templates, and `{name@group,}` a ", " list of such parts. The overlay's English catalog must say exactly these templates
//! (checked by the tests).

use domain::Text;

/// `(group, code, English template)`.
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    // Strategy names.
    (
        "name",
        "strategy_transmute_regal_exalt",
        "Transmute, augment, regal, exalt",
    ),
    (
        "name",
        "strategy_transmute_omens",
        "Transmute, augment, regal, exalts with side omens",
    ),
    ("name", "strategy_essence_spam_preset", "Essence spam"),
    ("name", "strategy_chaos_spam", "Chaos spam"),
    (
        "name",
        "strategy_alchemy_annul",
        "Alchemy, then annul unwanted mods and exalt",
    ),
    (
        "name",
        "strategy_chaos_whittling",
        "Alchemy, then chaos with Whittling",
    ),
    (
        "name",
        "strategy_chaos_erasure",
        "Alchemy, then chaos with Erasure omens on the unwanted side",
    ),
    (
        "name",
        "strategy_regal_annul",
        "Regal, then annul unwanted mods and re-exalt with side omens",
    ),
    (
        "name",
        "strategy_policy_fractured",
        "Best policy from the fractured base (decides at every step)",
    ),
    (
        "name",
        "strategy_policy",
        "Best policy (decides at every step)",
    ),
    (
        "name",
        "strategy_desecrate_fractured",
        "Fractured base, build with {currency} (side omens), then {bone} for the desecrated mod",
    ),
    (
        "name",
        "strategy_desecrate_regal",
        "Regal, build with {currency} (side omens), then {bone} for the desecrated mod",
    ),
    (
        "name",
        "strategy_fractured_finish",
        "Fractured base, then {currency} (side omens) and annulments",
    ),
    (
        "name",
        "strategy_into_rare",
        "Alchemy, {essence} for its mod, then fill and clean",
    ),
    (
        "name",
        "strategy_fracture_build",
        "Alchemy, {currency} on a target mod, then fill and clean",
    ),
    (
        "name",
        "strategy_two_stage_essence",
        "{essence} for the hardest mod, then fill and clean",
    ),
    (
        "name",
        "strategy_high_tier_exalt",
        "Regal, then {currency} slams toward missing sides",
    ),
    (
        "name",
        "strategy_hinekora",
        "Regal, then exalts previewed with {lock}",
    ),
    (
        "name",
        "strategy_essence_omens",
        "{essence}, then exalts with side omens",
    ),
    (
        "name",
        "strategy_desecration_finish",
        "Regal and exalt, then {bone}",
    ),
    (
        "name",
        "strategy_buy_partial",
        "Buy {label}, then fill and clean",
    ),
    (
        "name",
        "strategy_essence_spam",
        "{essence} spam, then exalts",
    ),
    // Modelling notes.
    (
        "note",
        "note_rune_family_unknown",
        "The rune effect \"Can roll {family} modifiers\" is not in the crafting data: the planner leaves it out.",
    ),
    (
        "note",
        "note_omen",
        "One omen per currency use (whether omens stack is unconfirmed).",
    ),
    (
        "note",
        "note_reveal",
        "Desecration: the revealed options are modelled as independent draws and the best one for the target is kept; the reveal shows 3 options (Omen of Abyssal Echoes: 3 more, once); that they include regular mods is seen on real items, not in the official notes.",
    ),
    (
        "note",
        "note_foresee",
        "Hinekora's Lock: previews of different currencies are taken as independent; if no preview is good enough, start over.",
    ),
    (
        "note",
        "note_weights",
        "Chances use the data's weights (uniform within the eligible pool unless observed weights are loaded): estimates.",
    ),
    (
        "note",
        "note_fractured_base",
        "Starts from a bought base that already has the fractured target mod (and nothing else worth keeping); starting over means buying another.",
    ),
    (
        "note",
        "note_essence_only",
        "A target mod only an essence gives: its Perfect Essence replaces a mod as soon as the item has one not in the target (with the side's crystallisation omen when the side is full), and again whenever the mod is lost.",
    ),
    (
        "note",
        "note_desecrate",
        "Desecration: the revealed options come from the item's regular pool and the Abyssal mods; an unwanted desecrated mod is removed with an Omen of Light before trying again.",
    ),
    (
        "note",
        "note_policy_lumped_approx",
        "Solved on lumped item states (mods the target doesn't need counted, not named; junk exclusivity approximated); omen effects beyond side and count, desecration and fracturing are left to the templates.",
    ),
    (
        "note",
        "note_policy_lumped",
        "Solved on lumped item states (mods the target doesn't need counted, not named); omen effects beyond side and count, desecration and fracturing are left to the templates.",
    ),
    (
        "note",
        "note_policy_full",
        "Solved over every item state reachable with the available currencies (Hinekora's Lock is left to the templates).",
    ),
    (
        "note",
        "note_buy_again",
        "Starting over means buying another {label} at {price}.",
    ),
    // Why a strategy was not ranked.
    ("skip", "skip_time", "time budget ran out"),
    (
        "skip",
        "skip_policy_unsettled",
        "the policy's values did not settle; the templates still rank",
    ),
    (
        "skip",
        "skip_policy_unreachable",
        "the target can't be reached with these currencies",
    ),
    (
        "skip",
        "skip_policy_too_large",
        "too many item states or out of time; the templates still rank",
    ),
    (
        "skip",
        "skip_prefix_cap",
        "the target needs {need} prefixes, a rare holds {cap}",
    ),
    (
        "skip",
        "skip_suffix_cap",
        "the target needs {need} suffixes, a rare holds {cap}",
    ),
    (
        "skip",
        "skip_prefix_cap_magic",
        "the target needs {need} prefixes, a magic item holds {cap}",
    ),
    (
        "skip",
        "skip_suffix_cap_magic",
        "the target needs {need} suffixes, a magic item holds {cap}",
    ),
    (
        "skip",
        "skip_unavailable",
        "`{id}` is not available or has no price",
    ),
    ("skip", "skip_no_data", "the data has no `{id}`"),
    (
        "skip",
        "skip_cant_give",
        "nothing in it can give {mod@label}",
    ),
    ("skip", "skip_cant_give", "nothing in it can give {mod}"),
    ("skip", "skip_never", "never reaches the target"),
    ("skip", "skip_cant_roll", "can't roll {mods}"),
    // A target mod's label (`Engine::label`): its text, then its notes.
    (
        "label",
        "craft_mod_with_notes",
        "{mod} ({notes@labelnote,})",
    ),
    ("labelnote", "craft_tier_1", "tier 1"),
    ("labelnote", "craft_tier_range", "tier 1-{max}"),
    (
        "labelnote",
        "craft_stat_at_least",
        "{stat} at least {value}",
    ),
    ("labelnote", "craft_at_least", "at least {value}"),
    ("skip", "skip_wrong_base", "{label} is a `{base}`"),
    // What the target leaves out.
    (
        "target",
        "target_fixed",
        "Runes, enchants and implicits are not crafted: socket the runes separately.",
    ),
    (
        "target",
        "target_corrupted",
        "The source item is corrupted: the crafted item won't be (corruption can't be planned).",
    ),
    (
        "target",
        "target_crafted_left_out",
        "Crafted mod left out: {stat} (no essence in the crafting data gives it).",
    ),
    (
        "target",
        "target_crafted_planned",
        "\"{stat}\" is marked crafted on the source item: planned as the mod it is (rolled or from an essence).",
    ),
    (
        "target",
        "target_crafted_essence",
        "\"{stat}\" is marked crafted on the source item: only {names} gives it, so the plans use that essence.",
    ),
    // Why an item is not crafted.
    (
        "start",
        "start_unique_or_other",
        "uniques and non-equipment items are bought, never crafted",
    ),
    ("start", "start_unique", "a unique is bought, never crafted"),
    // The policy guide (`mdp::render`) and the notes under a template guide.
    (
        "line",
        "policy_unreachable",
        "The target can't be reached with these currencies.",
    ),
    (
        "line",
        "policy_any_other",
        "- Any other item: start over with a new base.",
    ),
    ("line", "policy_best", "Best policy: expected cost {cost}"),
    (
        "line",
        "policy_line",
        "- If the item is {state@state}: {what@what} (expected cost from here {cost})",
    ),
    ("line", "craft_note_line", "Note: {note@note}"),
    ("what", "policy_done", "done, stop."),
    ("what", "policy_restart", "start over with a new base."),
    ("what", "policy_stuck", "stuck: start over."),
    ("what", "policy_use", "use {name}."),
    (
        "state",
        "policy_state_sides",
        "{rarity@rarity} with {prefixes} prefixes and {suffixes} suffixes ({met} of {total} target mods: {flags})",
    ),
    (
        "state",
        "policy_state_no_mods",
        "{rarity@rarity} with no mods ({met} of {total} target mods)",
    ),
    (
        "state",
        "policy_state_mods",
        "{rarity@rarity} with {mods} ({met} of {total} target mods)",
    ),
    // Custom items (Craft tab).
    (
        "custom",
        "custom_no_base",
        "no crafting data for the base {base}",
    ),
    (
        "custom",
        "custom_needs_target",
        "a custom item needs a target",
    ),
    (
        "custom",
        "custom_invalid",
        "the custom item can't be crafted as it is: change it and plan again",
    ),
    (
        "custom",
        "custom_too_big",
        "the custom item is too large to check",
    ),
    ("rarity", "rarity_normal", "normal"),
    ("rarity", "rarity_magic", "magic"),
    ("rarity", "rarity_rare", "rare"),
];

/// `english` as the code of the first `group` template it matches, else as plain text.
pub fn coded(group: &str, english: &str) -> Text {
    TEMPLATES
        .iter()
        .filter(|(g, _, _)| *g == group)
        .find_map(|(_, code, template)| matches(code, template, english))
        .unwrap_or_else(|| Text::plain(english))
}

/// Every text of `english` coded with `group`.
pub fn coded_all(group: &str, english: &[String]) -> Vec<Text> {
    english.iter().map(|e| coded(group, e)).collect()
}

/// `english` read with `template`: literal parts in order, each placeholder taking a
/// non-empty run (every split is tried, so a value may contain the next literal).
fn matches(code: &str, template: &str, english: &str) -> Option<Text> {
    let mut parts = template.split('{');
    let head = parts.next()?;
    let mut pieces = Vec::new();
    for part in parts {
        let (name, literal) = part.split_once('}')?;
        pieces.push((name, literal));
    }
    let rest = english.strip_prefix(head)?;
    let mut text = Text::new(code, &[]);
    fill(&pieces, rest, &mut text).then_some(text)
}

fn fill(pieces: &[(&str, &str)], rest: &str, text: &mut Text) -> bool {
    let Some(((name, literal), more)) = pieces.split_first() else {
        return rest.is_empty();
    };
    if more.is_empty() && literal.is_empty() {
        return put(text, name, rest).is_some();
    }
    if literal.is_empty() {
        // Two placeholders in a row are never used.
        return false;
    }
    let mut from = 0;
    while let Some(at) = rest[from..].find(literal).map(|i| i + from) {
        let mut attempt = text.clone();
        if put(&mut attempt, name, &rest[..at]).is_some()
            && fill(more, &rest[at + literal.len()..], &mut attempt)
        {
            *text = attempt;
            return true;
        }
        from = at + 1;
        while !rest.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

fn put(text: &mut Text, name: &str, value: &str) -> Option<()> {
    if value.is_empty() {
        return None;
    }
    match name.split_once('@') {
        Some((name, group)) if group.ends_with(',') => {
            let group = group.trim_end_matches(',');
            let items: Vec<Text> = value.split(", ").map(|v| coded(group, v)).collect();
            if items.iter().any(|t| t.code == "plain") {
                return None;
            }
            text.nested
                .insert(name.to_string(), Text::list("join_comma", items));
        }
        Some((name, group)) => {
            // A nested part must match one of its templates: a split that leaves it plain
            // is the wrong split.
            let part = coded(group, value);
            if part.code == "plain" {
                return None;
            }
            text.nested.insert(name.to_string(), part);
        }
        None => {
            text.params.insert(name.to_string(), value.to_string());
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english(text: &Text) -> String {
        domain::catalog::render(text, &domain::catalog::english())
            .unwrap_or_else(|| panic!("not in the catalog: {text:?}"))
    }

    #[test]
    fn every_template_is_in_the_catalog_word_for_word() {
        let catalog = domain::catalog::english();
        for (_, code, template) in TEMPLATES {
            let Some(domain::catalog::Message::Plain(text)) = catalog.get(&format!("rust.{code}"))
            else {
                panic!("rust.{code} is missing from en.ts");
            };
            // Same words; nested parts are plain placeholders in the catalog.
            let plain: String = {
                let mut out = String::new();
                let mut rest = *template;
                while let Some(start) = rest.find('{') {
                    out.push_str(&rest[..start]);
                    let end = rest[start..].find('}').unwrap() + start;
                    let name = rest[start + 1..end].split('@').next().unwrap();
                    out.push_str(&format!("{{{name}}}"));
                    rest = &rest[end + 1..];
                }
                out.push_str(rest);
                out
            };
            assert_eq!(text, &plain, "rust.{code}");
        }
    }

    #[test]
    fn texts_round_trip_through_their_codes() {
        for english_text in [
            "Essence spam",
            "Essence of the Body spam, then exalts",
            "Regal, build with Exalted Orb (side omens), then Gnawed Jawbone for the desecrated mod",
            "Starting over means buying another Doom Coil at 12.50.",
            "the target needs 4 prefixes, a rare holds 3",
            "the target needs 2 prefixes, a magic item holds 1",
            "the target needs 2 suffixes, a magic item holds 1",
            "nothing in it can give +# to Ward (tier 1-3, at least 20)",
            "nothing in it can give +# to Ward",
            "Crafted mod left out: +# to maximum Life (no essence in the crafting data gives it).",
            "\"+# to maximum Life\" is marked crafted on the source item: only Essence of the Body gives it, so the plans use that essence.",
            "- If the item is rare with 2 prefixes and 1 suffixes (1 of 3 target mods: #1 yes, #2 no, #3 no): use Exalted Orb. (expected cost from here 4.20)",
            "- If the item is magic with no mods (0 of 2 target mods): start over with a new base. (expected cost from here 9.00)",
            "Note: One omen per currency use (whether omens stack is unconfirmed).",
        ] {
            let group = if english_text.starts_with("- ") || english_text.starts_with("Note") {
                "line"
            } else if english_text.starts_with("Starting") {
                "note"
            } else if english_text.starts_with("the target") || english_text.starts_with("nothing")
            {
                "skip"
            } else if english_text.starts_with("Crafted") || english_text.starts_with('"') {
                "target"
            } else {
                "name"
            };
            let text = coded(group, english_text);
            assert_ne!(text.code, "plain", "{english_text}");
            assert_eq!(english(&text), english_text);
        }
        assert_eq!(coded("name", "Something new").code, "plain");
        assert_eq!(english(&coded("name", "Something new")), "Something new");
    }
}
