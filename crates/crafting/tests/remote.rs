//! Published league bundles: download, verify, cache, fall back. No network: a fake fetch.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crafting::League;
use crafting::remote::{
    BUNDLE_FORMAT, Bundle, DataOrigin, Fetch, Index, IndexEntry, LeagueStore, sha256_hex,
};

const INDEX: &str = "https://example.test/updates/crafting-data/index.json";
const BASE: &str = "https://example.test/updates/crafting-data";

fn synthetic_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/synthetic")
}

fn bundled() -> Result<League, crafting::LoadError> {
    League::load(&synthetic_dir())
}

/// Serves fixed bodies and records what was asked.
#[derive(Default)]
struct FakeFetch {
    bodies: HashMap<String, Vec<u8>>,
    asked: RefCell<Vec<String>>,
}

impl Fetch for FakeFetch {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
        self.asked.borrow_mut().push(url.to_string());
        let body = self.bodies.get(url).ok_or("404")?;
        if body.len() as u64 > max_bytes {
            return Err("too big".into());
        }
        Ok(body.clone())
    }
}

/// A league `id` published from the synthetic folder, its manifest renamed so it differs
/// from the bundled fallback.
fn published(id: &str, league_name: &str) -> (FakeFetch, String) {
    let mut bundle = Bundle::from_dir(id, &synthetic_dir()).unwrap();
    bundle.files.get_mut("manifest.json").unwrap()["league"] = league_name.into();
    let bytes = bundle.to_bytes();
    let sha = sha256_hex(&bytes);
    let index = Index {
        format: BUNDLE_FORMAT,
        leagues: vec![IndexEntry {
            id: id.into(),
            league: league_name.into(),
            game_version: "synthetic".into(),
            path: format!("{id}/{sha}.json"),
            sha256: sha.clone(),
            size: bytes.len() as u64,
        }],
    };
    let mut fetch = FakeFetch::default();
    fetch
        .bodies
        .insert(INDEX.into(), serde_json::to_vec(&index).unwrap());
    fetch
        .bodies
        .insert(format!("{BASE}/{id}/{sha}.json"), bytes);
    (fetch, sha)
}

fn store(test: &str) -> LeagueStore {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crafting-remote")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    LeagueStore {
        index_url: INDEX.into(),
        cache_dir: dir,
        keep: 2,
    }
}

#[test]
fn downloads_verifies_and_caches_then_reuses_the_cache() {
    let s = store("download");
    let (fetch, sha) = published("rites", "Rites");
    let first = s.load("rites", Some(&fetch), bundled).unwrap();
    assert_eq!(first.origin, DataOrigin::Downloaded);
    assert_eq!(first.sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(first.league.manifest.league, "Rites");
    assert!(
        s.cache_dir
            .join("rites")
            .join(format!("{sha}.json"))
            .is_file()
    );

    fetch.asked.borrow_mut().clear();
    let second = s.load("rites", Some(&fetch), bundled).unwrap();
    assert_eq!(second.origin, DataOrigin::Current);
    assert_eq!(*fetch.asked.borrow(), vec![INDEX.to_string()], "index only");
}

#[test]
fn a_tampered_bundle_is_refused() {
    let s = store("tampered");
    let (mut fetch, sha) = published("rites", "Rites");
    let url = format!("{BASE}/rites/{sha}.json");
    let body = fetch.bodies.get_mut(&url).unwrap();
    let i = body.iter().position(|b| *b == b'R').unwrap();
    body[i] = b'X';
    let got = s.load("rites", Some(&fetch), bundled).unwrap();
    match &got.origin {
        DataOrigin::Bundled { reason } => assert!(reason.contains("hash"), "{reason}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(got.league.manifest.league, "Synthetic");
    assert!(
        !s.cache_dir
            .join("rites")
            .join(format!("{sha}.json"))
            .exists()
    );
}

#[test]
fn offline_or_failing_uses_the_cache_then_the_bundled_data() {
    let s = store("offline");
    let none = s.load("rites", None, bundled).unwrap();
    assert_eq!(
        none.origin,
        DataOrigin::Bundled {
            reason: "offline".into()
        }
    );

    let (fetch, sha) = published("rites", "Rites");
    s.load("rites", Some(&fetch), bundled).unwrap();
    let stale = s.load("rites", None, bundled).unwrap();
    assert!(matches!(stale.origin, DataOrigin::Stale { .. }));
    assert_eq!(stale.sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(stale.league.manifest.league, "Rites");

    // Index down: the cache still serves.
    let down = FakeFetch::default();
    let got = s.load("rites", Some(&down), bundled).unwrap();
    assert!(matches!(&got.origin, DataOrigin::Stale { reason, .. } if reason.contains("404")));

    // A corrupted cache file is not used.
    std::fs::write(s.cache_dir.join("rites").join(format!("{sha}.json")), b"{}").unwrap();
    let got = s.load("rites", None, bundled).unwrap();
    assert!(matches!(got.origin, DataOrigin::Bundled { .. }));
}

#[test]
fn malformed_index_entries_are_refused() {
    let s = store("malformed");
    let (mut fetch, sha) = published("rites", "Rites");

    // Unknown league.
    let got = s.load("other", Some(&fetch), bundled).unwrap();
    assert!(
        matches!(&got.origin, DataOrigin::Bundled { reason } if reason.contains("not published"))
    );

    // A path that leaves the league folder.
    let mut index: Index = serde_json::from_slice(&fetch.bodies[INDEX]).unwrap();
    index.leagues[0].path = format!("../{sha}.json");
    fetch
        .bodies
        .insert(INDEX.into(), serde_json::to_vec(&index).unwrap());
    let got = s.load("rites", Some(&fetch), bundled).unwrap();
    assert!(matches!(&got.origin, DataOrigin::Bundled { reason } if reason.contains("malformed")));

    // A size that doesn't match.
    index.leagues[0].path = format!("rites/{sha}.json");
    index.leagues[0].size -= 1;
    fetch
        .bodies
        .insert(INDEX.into(), serde_json::to_vec(&index).unwrap());
    let got = s.load("rites", Some(&fetch), bundled).unwrap();
    assert!(matches!(got.origin, DataOrigin::Bundled { .. }));

    // Bad league id never touches the network or the disk.
    let got = s.load("../etc", Some(&fetch), bundled).unwrap();
    assert!(matches!(got.origin, DataOrigin::Bundled { .. }));

    // Unknown index format.
    index.format = BUNDLE_FORMAT + 1;
    fetch
        .bodies
        .insert(INDEX.into(), serde_json::to_vec(&index).unwrap());
    let got = s.load("rites", Some(&fetch), bundled).unwrap();
    assert!(matches!(&got.origin, DataOrigin::Bundled { reason } if reason.contains("format")));
}

#[test]
fn a_new_version_replaces_the_cache_keeping_the_last_two() {
    let s = store("versions");
    let mut shas = Vec::new();
    for name in ["Rites v1", "Rites v2", "Rites v3"] {
        let (fetch, sha) = published("rites", name);
        let got = s.load("rites", Some(&fetch), bundled).unwrap();
        assert_eq!(got.origin, DataOrigin::Downloaded);
        assert_eq!(got.league.manifest.league, name);
        shas.push(sha);
        // Distinct modification times for the newest-first order.
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let cached: Vec<_> = std::fs::read_dir(s.cache_dir.join("rites"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(cached.len(), 2, "{cached:?}");
    assert!(!cached.contains(&format!("{}.json", shas[0])));
    let stale = s.load("rites", None, bundled).unwrap();
    assert_eq!(stale.league.manifest.league, "Rites v3");
}

#[test]
fn bundles_round_trip_and_name_their_league() {
    let bundle = Bundle::from_dir("synthetic", &synthetic_dir()).unwrap();
    let bytes = bundle.to_bytes();
    assert_eq!(Bundle::parse(&bytes).unwrap(), bundle);
    let league = bundle.league().unwrap();
    assert_eq!(league.dataset, bundled().unwrap().dataset);
    // Same bytes, same hash: publishing twice gives the same path.
    assert_eq!(
        sha256_hex(&bytes),
        sha256_hex(
            &Bundle::from_dir("synthetic", &synthetic_dir())
                .unwrap()
                .to_bytes()
        )
    );
    assert!(crafting::remote::verify(&bytes, &sha256_hex(&bytes), "other").is_err());
    assert!(Bundle::from_dir("Bad Id", &synthetic_dir()).is_err());
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
