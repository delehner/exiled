//! An item sent to the overlay as JSON must come back as the same item: the overlay hands it
//! to commands (`classify_item`) that read it with `Deserialize`.

#[test]
fn every_fixture_survives_json() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut n = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "txt") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let Ok(item) = item_parser::parse(&text) else {
            continue;
        };
        let json = serde_json::to_string(&item).unwrap();
        let back: item_parser::Item =
            serde_json::from_str(&json).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(back, item, "{}", path.display());
        n += 1;
    }
    assert!(n > 30, "only {n} fixtures read");
}
