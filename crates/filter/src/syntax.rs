//! Lines and statements of the filter syntax.
//!
//! A [`Line`] keeps its text and its line ending exactly as read, so a document written
//! back is byte for byte what was parsed. A [`Rule`] (a condition or an action) is read
//! from a line on demand and never replaces it.

/// One line, without its terminator, and the terminator it had (`""` for a last line
/// without one, `"\n"` or `"\r\n"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub eol: String,
}

impl Line {
    /// A line ending in `\n`.
    pub fn new(text: impl Into<String>) -> Self {
        Line {
            text: text.into(),
            eol: "\n".into(),
        }
    }

    pub(crate) fn from_raw(raw: &str) -> Self {
        let (text, eol) = if let Some(t) = raw.strip_suffix("\r\n") {
            (t, "\r\n")
        } else if let Some(t) = raw.strip_suffix('\n') {
            (t, "\n")
        } else {
            (raw, "")
        };
        Line {
            text: text.to_string(),
            eol: eol.to_string(),
        }
    }

    /// The text without the leading whitespace and a UTF-8 byte order mark.
    fn trimmed(&self) -> &str {
        self.text.trim_start_matches('\u{feff}').trim_start()
    }

    pub fn is_blank(&self) -> bool {
        self.trimmed().is_empty()
    }

    pub fn is_comment(&self) -> bool {
        self.trimmed().starts_with('#')
    }

    /// The block kind when the line opens a block (`Show`, `Hide`, `Minimal`, alone or
    /// followed by a comment).
    pub fn block_kind(&self) -> Option<BlockKind> {
        let (words, _) = tokens(self.trimmed());
        match words.as_slice() {
            [w] => BlockKind::from_word(&w.value),
            _ => None,
        }
        .filter(|_| !self.is_comment())
    }

    /// `Import "file"` (optionally followed by `Optional`).
    pub fn import(&self) -> Option<Import> {
        let (words, _) = tokens(self.trimmed());
        match words.as_slice() {
            [kw, file, rest @ ..] if kw.value == "Import" => Some(Import {
                file: file.value.clone(),
                optional: rest.iter().any(|w| w.value == "Optional"),
            }),
            _ => None,
        }
    }

    /// The condition or action on the line, `None` for blanks, comments, block headers
    /// and imports.
    pub fn rule(&self) -> Option<Rule> {
        if self.is_blank() || self.is_comment() || self.block_kind().is_some() {
            return None;
        }
        let (words, comment) = tokens(self.trimmed());
        let (first, rest) = words.split_first()?;
        if first.value == "Import" {
            return None;
        }
        let (operator, args) = match rest.split_first() {
            Some((op, args)) if !op.quoted && is_operator(&op.value) => {
                (Some(op.value.clone()), args)
            }
            _ => (None, rest),
        };
        Some(Rule {
            keyword: first.value.clone(),
            operator,
            args: args.iter().map(|a| a.value.clone()).collect(),
            comment,
        })
    }

    /// The comment after `#` (a whole-line comment or one ending a statement).
    pub fn comment(&self) -> Option<String> {
        tokens(self.trimmed()).1
    }
}

/// An `Import` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub file: String,
    pub optional: bool,
}

/// The kind of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Show,
    Hide,
    /// Ruthless only; kept so a filter that has it still round-trips.
    Minimal,
}

impl BlockKind {
    fn from_word(word: &str) -> Option<Self> {
        match word {
            "Show" => Some(BlockKind::Show),
            "Hide" => Some(BlockKind::Hide),
            "Minimal" => Some(BlockKind::Minimal),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            BlockKind::Show => "Show",
            BlockKind::Hide => "Hide",
            BlockKind::Minimal => "Minimal",
        }
    }
}

/// A condition or action: `Keyword [operator] arg...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub keyword: String,
    pub operator: Option<String>,
    pub args: Vec<String>,
    pub comment: Option<String>,
}

impl Rule {
    pub fn is_condition(&self) -> bool {
        CONDITIONS.contains(&self.keyword.as_str())
    }

    pub fn is_action(&self) -> bool {
        ACTIONS.contains(&self.keyword.as_str())
    }
}

/// Conditions of the filter syntax (GGG's item filter guide, PoE 2 client).
pub const CONDITIONS: &[&str] = &[
    "AreaLevel",
    "BaseArmour",
    "BaseDamage",
    "BaseDefencePercentile",
    "BaseEnergyShield",
    "BaseEvasion",
    "BaseType",
    "BaseWard",
    "Class",
    "Corrupted",
    "CorruptedMods",
    "DropLevel",
    "EnchantmentPassiveNum",
    "EnchantmentPassiveNode",
    "FracturedItem",
    "GemLevel",
    "HasEnchantment",
    "HasExplicitMod",
    "HasImplicitMod",
    "HasInfluence",
    "Height",
    "Identified",
    "ItemLevel",
    "LinkedSockets",
    "MapTier",
    "Mirrored",
    "Quality",
    "Rarity",
    "Replica",
    "SocketGroup",
    "Sockets",
    "StackSize",
    "SynthesisedItem",
    "TransfiguredGem",
    "UnidentifiedItemTier",
    "WaystoneTier",
    "Width",
    "AnyEnchantment",
    "ArchnemesisMod",
    "AlternateQuality",
    "BlightedMap",
    "ElderItem",
    "ElderMap",
    "ShapedMap",
    "ShaperItem",
    "HasSearingExarchImplicit",
    "HasEaterOfWorldsImplicit",
    "GemQualityType",
    "HasCruciblePassiveTree",
    "Scourged",
    "ZanaMemory",
    "Foulborn",
    "ActiveSkillGem",
];

/// Actions (what a matching block does), `Continue` included.
pub const ACTIONS: &[&str] = &[
    "SetBorderColor",
    "SetTextColor",
    "SetBackgroundColor",
    "SetFontSize",
    "PlayAlertSound",
    "PlayAlertSoundPositional",
    "CustomAlertSound",
    "CustomAlertSoundOptional",
    "DisableDropSound",
    "EnableDropSound",
    "DisableDropSoundIfAlertSound",
    "EnableDropSoundIfAlertSound",
    "MinimapIcon",
    "PlayEffect",
    "Continue",
];

/// One word of a line: its value (quotes removed) and whether it was quoted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub value: String,
    pub quoted: bool,
}

fn is_operator(word: &str) -> bool {
    !word.is_empty() && word.len() <= 2 && word.chars().all(|c| matches!(c, '=' | '!' | '<' | '>'))
}

/// Splits a line into words (double quotes group, there are no escapes) and the comment
/// that starts at the first `#` outside quotes. An unterminated quote runs to the end.
pub(crate) fn tokens(line: &str) -> (Vec<Token>, Option<String>) {
    let mut out = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some(&(i, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '#' {
            return (out, Some(line[i + 1..].trim().to_string()));
        } else if c == '"' {
            chars.next();
            let mut value = String::new();
            for (_, c) in chars.by_ref() {
                if c == '"' {
                    break;
                }
                value.push(c);
            }
            out.push(Token {
                value,
                quoted: true,
            });
        } else {
            let mut value = String::new();
            while let Some(&(_, c)) = chars.peek() {
                if c.is_whitespace() || c == '#' || c == '"' {
                    break;
                }
                value.push(c);
                chars.next();
            }
            out.push(Token {
                value,
                quoted: false,
            });
        }
    }
    (out, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_quotes_and_comment() {
        let (words, comment) = tokens(r#"  BaseType == "Divine Orb" "Chaos Orb" # note # more"#);
        let values: Vec<_> = words.iter().map(|w| w.value.as_str()).collect();
        assert_eq!(values, ["BaseType", "==", "Divine Orb", "Chaos Orb"]);
        assert_eq!(comment.as_deref(), Some("note # more"));
    }

    #[test]
    fn hash_inside_quotes_is_not_a_comment() {
        let (words, comment) = tokens(r#"BaseType "A # B""#);
        assert_eq!(words[1].value, "A # B");
        assert_eq!(comment, None);
    }

    #[test]
    fn unterminated_quote_runs_to_the_end() {
        let (words, _) = tokens(r#"BaseType "Oops"#);
        assert_eq!(words[1].value, "Oops");
    }

    #[test]
    fn rule_with_and_without_operator() {
        let r = Line::new("  Rarity >= Rare").rule().unwrap();
        assert_eq!(
            (r.keyword.as_str(), r.operator.as_deref(), r.args.as_slice()),
            ("Rarity", Some(">="), &["Rare".to_string()][..])
        );
        let r = Line::new("SetFontSize 40").rule().unwrap();
        assert_eq!(r.operator, None);
        assert_eq!(r.args, ["40"]);
        assert!(r.is_action() && !r.is_condition());
        // A quoted "==" is a value, not an operator.
        let r = Line::new(r#"BaseType "==""#).rule().unwrap();
        assert_eq!(r.operator, None);
    }

    #[test]
    fn block_headers_and_imports() {
        assert_eq!(Line::new("Show").block_kind(), Some(BlockKind::Show));
        assert_eq!(
            Line::new("Hide # tag $type->x").block_kind(),
            Some(BlockKind::Hide)
        );
        assert_eq!(Line::new("# Show").block_kind(), None);
        assert_eq!(Line::new("Show extra").block_kind(), None);
        let i = Line::new(r#"Import "My.filter" Optional"#)
            .import()
            .unwrap();
        assert_eq!((i.file.as_str(), i.optional), ("My.filter", true));
        assert!(Line::new("Import \"x.filter\"").rule().is_none());
    }

    #[test]
    fn line_keeps_its_terminator() {
        assert_eq!(Line::from_raw("a\r\n").eol, "\r\n");
        assert_eq!(Line::from_raw("a\n").eol, "\n");
        assert_eq!(Line::from_raw("a").eol, "");
        assert_eq!(Line::from_raw("a\r").text, "a\r");
    }
}
