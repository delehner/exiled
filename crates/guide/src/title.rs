//! Levels and acts from the titles players give PoB's tree specs, skill sets and item sets
//! ("Level 1-12", "Lvl 30", "Act 2", "12-24", "Endgame").

/// What a title says about when a stage applies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TitleHint {
    /// First level of the range (or the single level).
    pub start: Option<u32>,
    /// Last level of the range (or the single level).
    pub end: Option<u32>,
    pub act: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    Number(u32),
    Dash,
}

fn tokens(title: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = title.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut n: u32 = 0;
            while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                n = n.saturating_mul(10).saturating_add(d);
                chars.next();
            }
            out.push(Token::Number(n));
        } else if c.is_alphabetic() {
            let mut w = String::new();
            while let Some(&c) = chars.peek() {
                if !c.is_alphabetic() {
                    break;
                }
                w.extend(c.to_lowercase());
                chars.next();
            }
            out.push(Token::Word(w));
        } else {
            if matches!(c, '-' | '–' | '—' | '~') {
                out.push(Token::Dash);
            }
            chars.next();
        }
    }
    out
}

/// A plausible character level.
fn level(n: u32) -> Option<u32> {
    (1..=100).contains(&n).then_some(n)
}

/// Reads a level range and an act from a title. Unknown titles give an empty hint.
pub fn parse(title: Option<&str>) -> TitleHint {
    let Some(title) = title else {
        return TitleHint::default();
    };
    let tokens = tokens(title);
    let mut hint = TitleHint::default();
    let range_at = |i: usize| -> (Option<u32>, Option<u32>) {
        let Some(Token::Number(start)) = tokens.get(i) else {
            return (None, None);
        };
        let end = match (tokens.get(i + 1), tokens.get(i + 2)) {
            (Some(Token::Dash), Some(Token::Number(end))) => Some(*end),
            (Some(Token::Word(w)), Some(Token::Number(end))) if w == "to" => Some(*end),
            _ => None,
        };
        let start = level(*start);
        let end = end.and_then(level).or(start);
        (start, end)
    };
    for (i, token) in tokens.iter().enumerate() {
        let Token::Word(word) = token else { continue };
        match word.as_str() {
            "act" if hint.act.is_none() => {
                if let Some(Token::Number(n)) = tokens.get(i + 1) {
                    hint.act = u8::try_from(*n).ok().filter(|a| (1..=10).contains(a));
                }
            }
            "level" | "lvl" | "lv" | "lev" | "levels" if hint.start.is_none() => {
                (hint.start, hint.end) = range_at(i + 1);
            }
            _ => {}
        }
    }
    // A bare range or number ("1-12", "30") is a level.
    if hint.start.is_none()
        && hint.act.is_none()
        && tokens.iter().all(|t| !matches!(t, Token::Word(_)))
    {
        (hint.start, hint.end) = range_at(0);
    }
    hint
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hint(title: &str) -> (Option<u32>, Option<u32>, Option<u8>) {
        let h = parse(Some(title));
        (h.start, h.end, h.act)
    }

    #[test]
    fn reads_levels_ranges_and_acts() {
        assert_eq!(hint("Level 30"), (Some(30), Some(30), None));
        assert_eq!(hint("Lvl 1-12"), (Some(1), Some(12), None));
        assert_eq!(hint("lv. 12 to 24"), (Some(12), Some(24), None));
        assert_eq!(hint("Act 2 (level 15)"), (Some(15), Some(15), Some(2)));
        assert_eq!(hint("Act 3"), (None, None, Some(3)));
        assert_eq!(hint("12-24"), (Some(12), Some(24), None));
        assert_eq!(hint("30"), (Some(30), Some(30), None));
    }

    #[test]
    fn ignores_titles_without_levels() {
        assert_eq!(hint("Default"), (None, None, None));
        assert_eq!(hint("Endgame 3 link"), (None, None, None));
        assert_eq!(hint("Level 400"), (None, None, None));
        assert_eq!(hint("Act 99"), (None, None, None));
        assert_eq!(parse(None), TitleHint::default());
    }
}
