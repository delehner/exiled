//! Test support: renders a [`Text`] with the overlay's English catalog
//! (`src/lib/i18n/locales/en.ts`) the way `src/lib/i18n/text.ts` does, so a crate's tests can
//! check that its codes say what its English text says.

use std::collections::BTreeMap;

use crate::Text;

/// Parameters that carry a raw number, with the decimals they are shown with (`code`,
/// `param`, digits). The overlay formats them for its language (`DECIMALS` in
/// `src/lib/i18n/text.ts`, kept equal by a test).
pub const DECIMALS: &[(&str, &str, usize)] = &[
    ("money_div", "amount", 2),
    ("money_unit", "amount", 0),
    ("policy_best", "cost", 2),
    ("policy_line", "cost", 2),
    ("note_buy_again", "price", 2),
];

/// One catalog message: plain, or plural forms by `count`.
#[derive(Debug, Clone)]
pub enum Message {
    Plain(String),
    Plural(BTreeMap<String, String>),
}

/// The English catalog, read from the overlay's source.
pub fn english() -> BTreeMap<String, Message> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/lib/i18n/locales/en.ts"
    );
    let source = std::fs::read_to_string(path).expect("reading en.ts");
    let mut out = BTreeMap::new();
    for line in source.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('"') else {
            continue;
        };
        let Some((key, value)) = rest.split_once("\": ") else {
            continue;
        };
        let value = value.trim_end_matches(',');
        let message =
            if let Some(forms) = value.strip_prefix("{ ").and_then(|v| v.strip_suffix(" }")) {
                let mut map = BTreeMap::new();
                // `one: "…", other: "…"`: each form is a JSON string.
                let mut rest = forms;
                while let Some((form, after)) = rest.split_once(": ") {
                    let (text, used) = json_string(after).expect("JSON string");
                    map.insert(form.trim().to_string(), text);
                    rest = after[used..].trim_start_matches(", ");
                }
                Message::Plural(map)
            } else {
                Message::Plain(json_string(value).expect("JSON string").0)
            };
        out.insert(key.to_string(), message);
    }
    out
}

/// `text` in English, as the overlay renders it; `None` when a code is not in the catalog.
pub fn render(text: &Text, catalog: &BTreeMap<String, Message>) -> Option<String> {
    let parts = |sep_last: &str| -> Option<String> {
        let items = text
            .items
            .iter()
            .map(|t| render(t, catalog))
            .collect::<Option<Vec<_>>>()?;
        Some(match items.len() {
            0 => String::new(),
            1 => items[0].clone(),
            2 if !sep_last.is_empty() => format!("{} {sep_last} {}", items[0], items[1]),
            n if !sep_last.is_empty() => {
                format!("{}, {sep_last} {}", items[..n - 1].join(", "), items[n - 1])
            }
            _ => items.join(", "),
        })
    };
    match text.code.as_str() {
        "plain" => return text.params.get("text").cloned(),
        "list_and" => return parts("and"),
        "list_or" => return parts("or"),
        "list_unit" => return parts(""),
        code if code.starts_with("join_") => {
            let sep = match catalog.get(&format!("rust.{code}"))? {
                Message::Plain(sep) => sep.clone(),
                Message::Plural(_) => return None,
            };
            let items = text
                .items
                .iter()
                .map(|t| render(t, catalog))
                .collect::<Option<Vec<_>>>()?;
            return Some(items.join(&sep));
        }
        "list_slash" => {
            let items = text
                .items
                .iter()
                .map(|t| render(t, catalog))
                .collect::<Option<Vec<_>>>()?;
            return Some(items.join(" / "));
        }
        _ => {}
    }
    let key = if text.code.contains('.') {
        text.code.clone()
    } else {
        format!("rust.{}", text.code)
    };
    let template = match catalog.get(&key)? {
        Message::Plain(t) => t.clone(),
        Message::Plural(forms) => {
            let count = text.params.get("count").map(String::as_str);
            let form = if count == Some("1") { "one" } else { "other" };
            forms.get(form)?.clone()
        }
    };
    let mut out = template;
    for (name, value) in &text.params {
        let digits = DECIMALS
            .iter()
            .find(|(c, p, _)| *c == text.code && p == name)
            .map(|(_, _, d)| *d);
        let value = match (digits, value.parse::<f64>()) {
            (Some(d), Ok(n)) => format!("{n:.d$}"),
            _ => value.clone(),
        };
        out = out.replace(&format!("{{{name}}}"), &value);
    }
    for (name, nested) in &text.nested {
        out = out.replace(&format!("{{{name}}}"), &render(nested, catalog)?);
    }
    Some(out)
}

/// A JSON string at the start of `s` (as `gen.py` writes it: UTF-8, simple escapes) and the
/// bytes it took.
fn json_string(s: &str) -> Option<(String, usize)> {
    let mut chars = s.char_indices();
    if chars.next()?.1 != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, i + 1)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = (0..4)
                        .filter_map(|_| chars.next().map(|(_, c)| c))
                        .collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_match_the_overlay() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/lib/i18n/text.ts");
        let source = std::fs::read_to_string(path).expect("reading text.ts");
        for (code, param, digits) in DECIMALS {
            assert!(
                source.contains(&format!("\"{code}.{param}\": {digits},")),
                "{code}.{param} in text.ts"
            );
        }
        assert_eq!(source.matches("\": ").count(), DECIMALS.len());
    }

    #[test]
    fn raw_numbers_render_with_their_decimals() {
        let catalog = english();
        let price = Text::new("money_div", &[("amount", "1.23456".into())]);
        assert_eq!(render(&price, &catalog).unwrap(), "1.23 div");
        let unit = Text::new("money_unit", &[("amount", "12.2".into())]).with(
            "unit",
            Text::new("game_name", &[("name", "Exalted Orb".into())]),
        );
        assert_eq!(render(&unit, &catalog).unwrap(), "12 Exalted Orb");
    }
}
