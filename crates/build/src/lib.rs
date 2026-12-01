//! Decodes Path of Building (PoE 2 fork, "PathOfBuilding-PoE2") build codes into a typed
//! [`Build`].
//!
//! A build code is the build XML (`<PathOfBuilding2>` root), compressed with zlib and
//! encoded as URL-safe base64 (`+` → `-`, `/` → `_`). See
//! `docs/research/pob-poe2-format.md` for the format and its sources.
//!
//! Only the export format is read; no PoB code or data is embedded. Build site URLs
//! (pobb.in, poe.ninja...) are not fetched here.

mod item_text;
mod live_tree;
mod model;
mod overlay;
mod profile;
mod summary;
mod xml;

pub use live_tree::{Change, Kind, LiveStore, LiveTrees, LiveView, Recent, Signal};
pub use model::*;
pub use summary::{BuildSummary, EquippedItem, GemUse, SkillGroupSummary};

use std::io::Read;

use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use flate2::read::{GzDecoder, ZlibDecoder};

/// Longest build code accepted, in bytes. Real codes are tens of kilobytes.
pub const MAX_CODE_LEN: usize = 2 * 1024 * 1024;

/// Largest inflated XML accepted, in bytes (zip-bomb guard). Real builds are well under 1 MiB.
pub const MAX_XML_LEN: usize = 8 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("build code is empty")]
    Empty,
    #[error("build code is too long ({len} bytes, limit {MAX_CODE_LEN})")]
    CodeTooLong { len: usize },
    #[error("build code is not valid base64")]
    Base64(#[from] base64::DecodeError),
    #[error("build code is not valid zlib or gzip data")]
    Inflate(#[source] std::io::Error),
    #[error("decompressed build is larger than {MAX_XML_LEN} bytes")]
    TooLarge,
    #[error("decompressed build is not UTF-8")]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error("build XML is malformed")]
    Xml(#[from] roxmltree::Error),
    #[error("root element is `{0}`, expected `PathOfBuilding2` (is this a Path of Exile 1 build?)")]
    WrongRoot(String),
    #[error("build XML has no <Build> element")]
    MissingBuild,
    #[error("invalid `{attribute}` on <{element}>: {value:?}")]
    InvalidAttribute {
        element: String,
        attribute: &'static str,
        value: String,
    },
}

impl DecodeError {
    /// The error as a code and its values for the overlay's language (`rust.<code>` in
    /// `src/lib/i18n`); the English text stays in `Display`.
    pub fn text(&self) -> domain::Text {
        use domain::Text;
        match self {
            Self::Empty => Text::new("build_empty", &[]),
            Self::CodeTooLong { len } => Text::new(
                "build_too_long",
                &[
                    ("len", len.to_string()),
                    ("limit", MAX_CODE_LEN.to_string()),
                ],
            ),
            Self::Base64(_) => Text::new("build_base64", &[]),
            Self::Inflate(_) => Text::new("build_inflate", &[]),
            Self::TooLarge => Text::new("build_too_large", &[("limit", MAX_XML_LEN.to_string())]),
            Self::Utf8(_) => Text::new("build_utf8", &[]),
            Self::Xml(_) => Text::new("build_xml", &[]),
            Self::WrongRoot(root) => Text::new("build_wrong_root", &[("root", root.clone())]),
            Self::MissingBuild => Text::new("build_no_build", &[]),
            Self::InvalidAttribute {
                element,
                attribute,
                value,
            } => Text::new(
                "build_invalid_attribute",
                &[
                    ("element", element.clone()),
                    ("attribute", (*attribute).to_string()),
                    ("value", value.clone()),
                ],
            ),
        }
    }
}

/// Decodes a build code as PoB's "Import/Export Build" tab produces it.
///
/// Whitespace is ignored, padding is optional and the standard base64 alphabet is accepted
/// too (PoB's importer maps `-`/`_` back to `+`/`/`, so both work there as well).
pub fn decode(code: &str) -> Result<Build, DecodeError> {
    let xml = decode_to_xml(code)?;
    parse_xml(&xml)
}

/// Decodes a build code to its XML text without parsing it.
pub fn decode_to_xml(code: &str) -> Result<String, DecodeError> {
    if code.len() > MAX_CODE_LEN {
        return Err(DecodeError::CodeTooLong { len: code.len() });
    }
    let cleaned: String = code
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            other => other,
        })
        .collect();
    if cleaned.is_empty() {
        return Err(DecodeError::Empty);
    }

    const ENGINE: GeneralPurpose = GeneralPurpose::new(
        &alphabet::URL_SAFE,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    let compressed = ENGINE.decode(cleaned.as_bytes())?;
    let bytes = inflate(&compressed)?;
    Ok(String::from_utf8(bytes)?)
}

/// Parses build XML (e.g. a `.xml` file saved by PoB) into a [`Build`].
pub fn parse_xml(xml: &str) -> Result<Build, DecodeError> {
    if xml.len() > MAX_XML_LEN {
        return Err(DecodeError::TooLarge);
    }
    xml::parse(xml)
}

/// Inflates zlib data (what PoB writes) or gzip data (PoB's `Inflate` detects both), reading
/// at most [`MAX_XML_LEN`] bytes.
fn inflate(compressed: &[u8]) -> Result<Vec<u8>, DecodeError> {
    let reader: Box<dyn Read + '_> = if compressed.starts_with(&[0x1f, 0x8b]) {
        Box::new(GzDecoder::new(compressed))
    } else {
        Box::new(ZlibDecoder::new(compressed))
    };
    let limit = u64::try_from(MAX_XML_LEN)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let mut out = Vec::new();
    reader
        .take(limit)
        .read_to_end(&mut out)
        .map_err(DecodeError::Inflate)?;
    if out.len() > MAX_XML_LEN {
        return Err(DecodeError::TooLarge);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::Write;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
        enc.write_all(data).expect("write to Vec");
        enc.finish().expect("finish to Vec")
    }

    #[test]
    fn rejects_empty_code() {
        assert!(matches!(decode("  \n "), Err(DecodeError::Empty)));
    }

    #[test]
    fn rejects_overlong_code() {
        let code = "A".repeat(MAX_CODE_LEN + 1);
        assert!(matches!(
            decode(&code),
            Err(DecodeError::CodeTooLong { .. })
        ));
    }

    #[test]
    fn rejects_invalid_base64() {
        assert!(matches!(decode("not*base64!"), Err(DecodeError::Base64(_))));
    }

    #[test]
    fn rejects_data_that_is_not_compressed() {
        let code = base64::engine::general_purpose::URL_SAFE.encode(b"<PathOfBuilding2/>");
        assert!(matches!(decode(&code), Err(DecodeError::Inflate(_))));
    }

    #[test]
    fn rejects_zip_bomb() {
        // 9 MiB of zeros deflates to a few kilobytes.
        let bomb = zlib(&vec![b' '; MAX_XML_LEN + 1024 * 1024]);
        assert!(bomb.len() < 64 * 1024);
        let code = base64::engine::general_purpose::URL_SAFE.encode(bomb);
        assert!(matches!(decode(&code), Err(DecodeError::TooLarge)));
    }

    #[test]
    fn accepts_gzip() {
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(b"<PathOfBuilding2><Build level=\"3\"/></PathOfBuilding2>")
            .expect("write to Vec");
        let gz = enc.finish().expect("finish to Vec");
        let code = base64::engine::general_purpose::URL_SAFE.encode(gz);
        assert_eq!(decode(&code).expect("valid gzip build").level, Some(3));
    }

    #[test]
    fn rejects_non_utf8() {
        let code = base64::engine::general_purpose::URL_SAFE.encode(zlib(&[0xff, 0xfe, 0x00]));
        assert!(matches!(decode(&code), Err(DecodeError::Utf8(_))));
    }
}
