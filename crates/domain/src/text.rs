//! A message for the UI as a stable code and its values. The overlay shows it in the
//! player's language (`src/lib/i18n`, key `rust.<code>`); the English text travels next to
//! it (for logs, the agent and older UIs), so a code the UI does not know still shows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub code: String,
    pub params: BTreeMap<String, String>,
    /// Parts that are messages themselves (a condition inside a step), rendered first and
    /// put in place of the `{name}` placeholder of the same name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nested: BTreeMap<String, Text>,
    /// The parts of a list code (`list_and`, `list_or`, `list_unit`), in order: the UI joins
    /// them the way its language does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Text>,
}

impl Text {
    pub fn new(code: &str, params: &[(&str, String)]) -> Self {
        Self {
            code: code.to_string(),
            params: params
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
            ..Self::default()
        }
    }

    /// Text shown as is: a name from the game data or the build (no translation).
    pub fn plain(text: impl Into<String>) -> Self {
        Self::new("plain", &[("text", text.into())])
    }

    /// The parts joined as "a and b" (`list_and`), "a or b" (`list_or`) or "a, b"
    /// (`list_unit`).
    pub fn list(code: &str, items: Vec<Text>) -> Self {
        Self {
            code: code.to_string(),
            items,
            ..Self::default()
        }
    }

    /// Adds a nested message for the `{name}` placeholder.
    #[must_use]
    pub fn with(mut self, name: &str, text: Text) -> Self {
        self.nested.insert(name.to_string(), text);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_and_list_parts_are_left_out_when_empty() {
        let t = Text::new("vendor_over_limit", &[("limit", "50".into())]);
        assert_eq!(
            serde_json::to_value(&t).unwrap(),
            serde_json::json!({"code": "vendor_over_limit", "params": {"limit": "50"}})
        );
        let l = Text::list("list_and", vec![Text::plain("a"), Text::plain("b")])
            .with("x", Text::plain("c"));
        let back: Text = serde_json::from_value(serde_json::to_value(&l).unwrap()).unwrap();
        assert_eq!(back, l);
    }
}
