//! A message for the UI as a stable code and its values. The overlay shows it in the
//! player's language (`src/lib/i18n`, key `rust.<code>`); the English text travels next to
//! it (for logs, the agent and older UIs), so a code the UI does not know still shows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub code: String,
    pub params: BTreeMap<String, String>,
}

impl Text {
    pub fn new(code: &str, params: &[(&str, String)]) -> Self {
        Self {
            code: code.to_string(),
            params: params
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        }
    }
}
