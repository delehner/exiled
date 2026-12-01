//! NeverSink's PoE 2 loot filter (MIT, <https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2>):
//! the release this version of exiled knows, with the size and SHA-256 of each strictness
//! file. The files are never bundled: the shell downloads one on the player's click,
//! checks it against this table and keeps it in the app's cache folder.
//!
//! The credits (his header comments) stay in the file untouched; the generated filter
//! keeps them and the header names him and the license.

use sha2::{Digest, Sha256};

/// The release tag the table is for.
pub const VERSION: &str = "0.10.4a";
/// The commit the tag points to; files are fetched by commit, which never moves.
pub const COMMIT: &str = "1fc5b3ab99644388263fc991f832d9fac24a1f5d";
pub const REPOSITORY: &str = "https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2";
pub const LICENSE: &str = "MIT";

/// One strictness file of the release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin {
    /// 0 (soft) to 6 (uber plus strict).
    pub strictness: u8,
    /// The strictness as the file's `TYPE` header calls it.
    pub label: &'static str,
    /// The file name in the repository.
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub const PINS: [Pin; 7] = [
    Pin {
        strictness: 0,
        label: "0-SOFT",
        file: "NeverSink's filter 2 - 0-SOFT.filter",
        size: 252_301,
        sha256: "efec5f864e8f82707502fdf03ec6c1eb1d4844da4de5e6c1a13590f174aceb36",
    },
    Pin {
        strictness: 1,
        label: "1-REGULAR",
        file: "NeverSink's filter 2 - 1-REGULAR.filter",
        size: 252_645,
        sha256: "4600483a99c018a0b03a928cf3f21e067fd8da19a486189055db68e08863367a",
    },
    Pin {
        strictness: 2,
        label: "2-SEMI-STRICT",
        file: "NeverSink's filter 2 - 2-SEMI-STRICT.filter",
        size: 252_688,
        sha256: "6892e2bf3e45fc550e1610aa7a914b7dbca213c943e8d78312ff76cc85c8a766",
    },
    Pin {
        strictness: 3,
        label: "3-STRICT",
        file: "NeverSink's filter 2 - 3-STRICT.filter",
        size: 252_728,
        sha256: "9d061e4fcc77c2b59d78d3d6d35cdaec19ba54aa7b684a3217b6c4d969d1ce63",
    },
    Pin {
        strictness: 4,
        label: "4-VERY-STRICT",
        file: "NeverSink's filter 2 - 4-VERY-STRICT.filter",
        size: 251_573,
        sha256: "6f8112c26fab65a1599382257fdc1157af9244bead725b5889c20de96ea55e4e",
    },
    Pin {
        strictness: 5,
        label: "5-UBER-STRICT",
        file: "NeverSink's filter 2 - 5-UBER-STRICT.filter",
        size: 251_246,
        sha256: "f39f715113d01d4f5a127a6e55df8ffed1b00bca024d0dc4eab7b24c91d88aec",
    },
    Pin {
        strictness: 6,
        label: "6-UBER-PLUS-STRICT",
        file: "NeverSink's filter 2 - 6-UBER-PLUS-STRICT.filter",
        size: 250_517,
        sha256: "0e5a7fb27e5f1fa04e8fe2b2d42b3517eb2b8224d370ddd373d44875bf08b8b5",
    },
];

/// The cache file name of a pin (ours, not the repository's).
pub fn cache_name(pin: &Pin) -> String {
    format!("{}.filter", pin.label)
}

/// The cached text of `pin` in `dir`, only when it is there and passes the pin's size and
/// SHA-256 check (a file with the right size but another content is not "cached").
pub fn read_cached(dir: &std::path::Path, pin: &Pin) -> Option<String> {
    let bytes = std::fs::read(dir.join(cache_name(pin))).ok()?;
    pin.verify(&bytes).ok()?;
    String::from_utf8(bytes).ok()
}

/// The credit lines kept in the header of a filter built on his.
pub const CREDIT: [&str; 2] = [
    "Base filter: NeverSink's Indepth Loot Filter for Path of Exile 2 (MIT license, copyright NeverSink).",
    "Source and credits are kept below, unchanged: https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2",
];

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VerifyError {
    #[error("the download is not the expected size")]
    Size,
    #[error("the download does not match the pinned SHA-256")]
    Hash,
}

pub fn pin(strictness: u8) -> Option<&'static Pin> {
    PINS.iter().find(|p| p.strictness == strictness)
}

impl Pin {
    /// Where the file is downloaded from (fixed host, the commit, the encoded file name).
    pub fn url(&self) -> String {
        let name: String = self
            .file
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                    char::from(b).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect();
        format!(
            "https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/{COMMIT}/{name}"
        )
    }

    /// Size and SHA-256 against the pin.
    pub fn verify(&self, bytes: &[u8]) -> Result<(), VerifyError> {
        if u64::try_from(bytes.len()).ok() != Some(self.size) {
            return Err(VerifyError::Size);
        }
        let digest = Sha256::digest(bytes);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if hex == self.sha256 {
            Ok(())
        } else {
            Err(VerifyError::Hash)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_complete_and_sane() {
        for (i, p) in PINS.iter().enumerate() {
            assert_eq!(usize::from(p.strictness), i);
            assert_eq!(p.sha256.len(), 64);
            assert!(p.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(p.file.ends_with(&format!("{}.filter", p.label)));
            assert!((1..=crate::MAX_BYTES as u64).contains(&p.size));
        }
        assert_eq!(COMMIT.len(), 40);
        assert!(pin(7).is_none());
    }

    #[test]
    fn urls_point_at_the_pinned_commit_and_encode_the_name() {
        let url = pin(2).unwrap().url();
        assert_eq!(
            url,
            format!(
                "https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/{COMMIT}/NeverSink%27s%20filter%202%20-%202-SEMI-STRICT.filter"
            )
        );
    }

    #[test]
    fn verify_refuses_wrong_size_and_wrong_content() {
        let p = pin(0).unwrap();
        assert_eq!(p.verify(b"short"), Err(VerifyError::Size));
        let same_size = vec![b'x'; usize::try_from(p.size).unwrap()];
        assert_eq!(p.verify(&same_size), Err(VerifyError::Hash));
    }

    #[test]
    fn cached_needs_the_right_hash_not_just_the_size() {
        let dir = std::env::temp_dir().join(format!("exiled-ns-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = pin(0).unwrap();
        assert_eq!(read_cached(&dir, p), None, "missing");
        std::fs::write(
            dir.join(cache_name(p)),
            vec![b'x'; usize::try_from(p.size).unwrap()],
        )
        .unwrap();
        assert_eq!(read_cached(&dir, p), None, "right size, wrong hash");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn verify_accepts_the_pinned_hash() {
        // A pin for a known text: the hash of "abc".
        let p = Pin {
            strictness: 0,
            label: "x",
            file: "x.filter",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        assert_eq!(p.verify(b"abc"), Ok(()));
        assert_eq!(p.verify(b"abd"), Err(VerifyError::Hash));
    }
}
