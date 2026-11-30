//! The lossless document: lines grouped into text, blocks and imports.

use crate::syntax::{BlockKind, Import, Line, Rule};

/// The largest text [`Document::parse`] accepts (the reader refuses bigger files too).
pub const MAX_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("the filter is larger than {MAX_BYTES} bytes")]
    TooLarge,
    #[error("the file is not a text filter (it holds a NUL byte)")]
    NotText,
}

/// A parsed filter. [`Document::to_text`] gives back exactly the text that was parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub items: Vec<Item>,
}

/// A piece of the document, in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// Comments and blank lines between blocks (the header, the table of contents).
    Text(Vec<Line>),
    Block(Block),
    /// A top-level `Import` line.
    Import(Line),
}

/// A `Show`/`Hide`/`Minimal` line and the conditions and actions under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// The header line first, then the body (rules, and comments between them). Blank and
    /// comment lines after the last rule belong to the next [`Item::Text`].
    pub lines: Vec<Line>,
}

impl Block {
    /// The body's conditions and actions, in order.
    pub fn rules(&self) -> impl Iterator<Item = Rule> + '_ {
        self.lines.iter().skip(1).filter_map(Line::rule)
    }

    /// Whether the block has `Continue`.
    pub fn continues(&self) -> bool {
        self.rules().any(|r| r.keyword == "Continue")
    }

    /// The comment on the header line (NeverSink's `$type->...` tags are there).
    pub fn header_comment(&self) -> Option<String> {
        self.lines.first().and_then(Line::comment)
    }

    /// `$key->value` tags of the header comment.
    pub fn tags(&self) -> Vec<(String, String)> {
        let Some(comment) = self.header_comment() else {
            return Vec::new();
        };
        comment
            .split_whitespace()
            .filter_map(|w| w.strip_prefix('$')?.split_once("->"))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
}

impl Document {
    /// Reads a filter. Anything it does not understand stays as it is (a line of unknown
    /// syntax is kept inside its block or text); only a text that is too large or not text
    /// is refused.
    pub fn parse(text: &str) -> Result<Document, ParseError> {
        if text.len() > MAX_BYTES {
            return Err(ParseError::TooLarge);
        }
        if text.contains('\0') {
            return Err(ParseError::NotText);
        }
        let mut items = Vec::new();
        let mut pending: Vec<Line> = Vec::new();
        let mut block: Option<Block> = None;

        for raw in text.split_inclusive('\n') {
            let line = Line::from_raw(raw);
            if let Some(kind) = line.block_kind() {
                flush_block(&mut items, &mut pending, block.take());
                flush_text(&mut items, &mut pending);
                block = Some(Block {
                    kind,
                    lines: vec![line],
                });
            } else if line.import().is_some() {
                flush_block(&mut items, &mut pending, block.take());
                flush_text(&mut items, &mut pending);
                items.push(Item::Import(line));
            } else if let Some(b) = block.as_mut() {
                b.lines.push(line);
            } else {
                pending.push(line);
            }
        }
        flush_block(&mut items, &mut pending, block.take());
        flush_text(&mut items, &mut pending);
        Ok(Document { items })
    }

    /// The text of the document, byte for byte.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            match item {
                Item::Text(lines) => push_lines(&mut out, lines),
                Item::Block(b) => push_lines(&mut out, &b.lines),
                Item::Import(l) => push_lines(&mut out, std::slice::from_ref(l)),
            }
        }
        out
    }

    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.items.iter().filter_map(|i| match i {
            Item::Block(b) => Some(b),
            _ => None,
        })
    }

    pub fn imports(&self) -> impl Iterator<Item = Import> + '_ {
        self.items.iter().filter_map(|i| match i {
            Item::Import(l) => l.import(),
            _ => None,
        })
    }
}

fn push_lines(out: &mut String, lines: &[Line]) {
    for l in lines {
        out.push_str(&l.text);
        out.push_str(&l.eol);
    }
}

fn flush_text(items: &mut Vec<Item>, pending: &mut Vec<Line>) {
    if !pending.is_empty() {
        items.push(Item::Text(std::mem::take(pending)));
    }
}

/// Ends the open block; blank and comment lines after its last rule go back to `pending`
/// (they are the comments of what follows, such as a section title).
fn flush_block(items: &mut Vec<Item>, pending: &mut Vec<Line>, block: Option<Block>) {
    let Some(mut block) = block else { return };
    let mut keep = block.lines.len();
    while keep > 1 && (block.lines[keep - 1].is_blank() || block.lines[keep - 1].is_comment()) {
        keep -= 1;
    }
    let tail = block.lines.split_off(keep);
    items.push(Item::Block(block));
    pending.extend(tail);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# header\n\nShow # $type->gold $tier->s\n  BaseType == \"Gold\"\n  # why\n  SetFontSize 40\n\n# section\nHide\n  Rarity Normal\nImport \"x.filter\" Optional\nShow";

    #[test]
    fn groups_text_blocks_and_imports() {
        let doc = Document::parse(SAMPLE).unwrap();
        let kinds: Vec<_> = doc
            .items
            .iter()
            .map(|i| match i {
                Item::Text(l) => format!("text{}", l.len()),
                Item::Block(b) => format!("{}{}", b.kind.word(), b.lines.len()),
                Item::Import(_) => "import".into(),
            })
            .collect();
        // The blank line and the section comment after the first block lead the next one.
        assert_eq!(
            kinds,
            ["text2", "Show4", "text2", "Hide2", "import", "Show1"]
        );
        assert_eq!(doc.imports().next().unwrap().file, "x.filter");
    }

    #[test]
    fn round_trips_every_line_ending() {
        for text in [
            SAMPLE.to_string(),
            SAMPLE.replace('\n', "\r\n"),
            format!("\u{feff}{SAMPLE}\n"),
            "Show\n  Class \"A\"\r\n  SetFontSize 30\n\n\n".to_string(),
            String::new(),
            "no filter syntax here\n\"unterminated\n".to_string(),
        ] {
            assert_eq!(Document::parse(&text).unwrap().to_text(), text);
        }
    }

    #[test]
    fn block_rules_and_tags() {
        let doc = Document::parse(SAMPLE).unwrap();
        let b = doc.blocks().next().unwrap();
        assert_eq!(
            b.tags(),
            [("type".into(), "gold".into()), ("tier".into(), "s".into())]
        );
        let kw: Vec<_> = b.rules().map(|r| r.keyword).collect();
        assert_eq!(kw, ["BaseType", "SetFontSize"]);
        assert!(!b.continues());
    }

    #[test]
    fn refuses_binary_and_huge_input() {
        assert_eq!(Document::parse("Show\0"), Err(ParseError::NotText));
        let big = "#".repeat(MAX_BYTES + 1);
        assert_eq!(Document::parse(&big), Err(ParseError::TooLarge));
    }

    #[test]
    fn continue_is_seen() {
        let doc = Document::parse("Show\n  Class \"Bows\"\n  Continue\n").unwrap();
        assert!(doc.blocks().next().unwrap().continues());
    }
}
