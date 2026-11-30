//! Round trips on small synthetic filters (no real author's filter is in the repo).

use filter::{Document, Item, info};

const FIXTURE: &str = include_str!("fixtures/synthetic-strict.filter");

#[test]
fn fixture_round_trips_in_every_line_ending() {
    for text in [
        FIXTURE.to_string(),
        FIXTURE.replace('\n', "\r\n"),
        FIXTURE.trim_end().to_string(),
        format!("\u{feff}{FIXTURE}"),
        // Mixed endings and trailing blanks stay as they are.
        FIXTURE.replacen('\n', "\r\n", 7) + "\n\n\n",
    ] {
        let doc = Document::parse(&text).unwrap();
        assert_eq!(doc.to_text(), text);
    }
}

#[test]
fn fixture_structure() {
    let doc = Document::parse(FIXTURE).unwrap();
    assert_eq!(doc.blocks().count(), 5);
    assert_eq!(doc.imports().count(), 1);
    let i = info(&doc);
    assert_eq!(i.kind.as_deref(), Some("2-SEMI-STRICT"));
    assert_eq!(i.version.as_deref(), Some("0.0.1"));
    assert_eq!((i.shows, i.hides, i.continues), (4, 1, 1));
    let first = doc.blocks().next().unwrap();
    assert_eq!(
        first.tags(),
        [
            ("type".to_string(), "currency".to_string()),
            ("tier".to_string(), "t1".to_string())
        ]
    );
    let rules: Vec<_> = first.rules().map(|r| r.keyword).collect();
    assert_eq!(rules.len(), 9);
    // The section comment after the first block leads the next block, not the first.
    assert!(
        matches!(&doc.items[2], Item::Text(t) if t.iter().any(|l| l.text.contains("[[0200]]")))
    );
}

#[test]
fn unknown_syntax_is_kept_not_dropped() {
    let doc = Document::parse(FIXTURE).unwrap();
    let last = doc.blocks().last().unwrap();
    assert!(
        last.lines
            .iter()
            .any(|l| l.text.contains("SomethingNewInTheNextPatch"))
    );
    assert!(doc.to_text().contains("???"));
}

/// Set `EXILED_FILTER_SAMPLE` to a real filter to check the parser on it by hand
/// (`cargo test -p filter -- --ignored`); real filters are never committed.
#[test]
#[ignore = "needs a real filter in EXILED_FILTER_SAMPLE"]
fn real_filter_round_trips() {
    let path = std::env::var("EXILED_FILTER_SAMPLE").expect("EXILED_FILTER_SAMPLE");
    let text = std::fs::read_to_string(path).unwrap();
    let doc = Document::parse(&text).unwrap();
    assert_eq!(doc.to_text(), text);
    let i = info(&doc);
    eprintln!("{i:?}");
    assert!(i.shows + i.hides > 10);
    let bad = filter::validate(&doc);
    eprintln!(
        "{} lines outside the allow-list, first: {:?}",
        bad.len(),
        bad.first()
    );
}
