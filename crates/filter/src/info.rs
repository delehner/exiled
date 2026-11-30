//! What a filter says about itself, for the player (no game data involved).

use serde::Serialize;

use crate::document::Document;
use crate::syntax::BlockKind;

/// Header facts and counts of a parsed filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FilterInfo {
    /// `# VERSION:` of the header (NeverSink's format).
    pub version: Option<String>,
    /// `# TYPE:` (the strictness, e.g. `2-SEMI-STRICT`).
    pub kind: Option<String>,
    pub style: Option<String>,
    pub author: Option<String>,
    pub shows: usize,
    pub hides: usize,
    /// Blocks with `Continue`.
    pub continues: usize,
    pub imports: usize,
}

/// Reads the header comments (the first 80 lines) and counts the blocks.
pub fn info(doc: &Document) -> FilterInfo {
    let mut out = FilterInfo::default();
    let head = doc.to_text();
    for line in head.lines().take(80) {
        let Some(rest) = line.trim_start_matches('\u{feff}').strip_prefix('#') else {
            continue;
        };
        let Some((key, value)) = rest.trim().split_once(':') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() || value.len() > 80 {
            continue;
        }
        let slot = match key.trim() {
            "VERSION" => &mut out.version,
            "TYPE" => &mut out.kind,
            "STYLE" => &mut out.style,
            "AUTHOR" => &mut out.author,
            _ => continue,
        };
        slot.get_or_insert_with(|| value.to_string());
    }
    for b in doc.blocks() {
        match b.kind {
            BlockKind::Hide => out.hides += 1,
            _ => out.shows += 1,
        }
        if b.continues() {
            out.continues += 1;
        }
    }
    out.imports = doc.imports().count();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_header_and_counts() {
        let text = "# VERSION:  1.2.3\n# TYPE: 2-SEMI-STRICT\n# STYLE: DEFAULT\n# AUTHOR: Someone\nShow\n  Continue\nHide\nShow\nImport \"a.filter\"\n";
        let i = info(&Document::parse(text).unwrap());
        assert_eq!(i.version.as_deref(), Some("1.2.3"));
        assert_eq!(i.kind.as_deref(), Some("2-SEMI-STRICT"));
        assert_eq!(i.style.as_deref(), Some("DEFAULT"));
        assert_eq!(i.author.as_deref(), Some("Someone"));
        assert_eq!((i.shows, i.hides, i.continues, i.imports), (2, 1, 1, 1));
    }

    #[test]
    fn a_filter_without_header_is_fine() {
        let i = info(&Document::parse("Show\n").unwrap());
        assert_eq!(i.version, None);
        assert_eq!(i.shows, 1);
    }
}
