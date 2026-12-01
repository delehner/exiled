//! Game icons for the overlay (`docs/architecture.md`, "Game icons").
//!
//! The app never ships game art. Every icon is a URL that GGG's own APIs return (the trade
//! `item.icon`, poe2scout's `IconUrl`), on the CDN they name. [`IconCache::get`] accepts
//! only `https://` URLs on the hosts of [`ALLOWED_HOSTS`], downloads at most
//! [`MAX_ICON_BYTES`] of a raster image (PNG, JPEG, WebP or GIF; never SVG or HTML), keeps it
//! on disk named by the SHA-256 of its URL, caps the whole cache at [`MAX_CACHE_BYTES`]
//! (oldest files go first) and hands the frontend a `data:` URL. Redirects are not followed.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use base64::Engine;
use sha2::{Digest, Sha256};

/// The only hosts an icon may come from: the CDN the official APIs return.
pub const ALLOWED_HOSTS: &[&str] = &["web.poecdn.com"];
/// One icon at most (game icons are a few KB; this is generous).
pub const MAX_ICON_BYTES: usize = 256 * 1024;
/// The whole cache: older icons are removed first when a new one would pass this.
pub const MAX_CACHE_BYTES: u64 = 32 * 1024 * 1024;
/// Longest URL accepted.
pub const MAX_URL_LEN: usize = 2048;
const TIMEOUT: Duration = Duration::from_secs(10);
/// A `.part` file older than this is a leftover of an interrupted write and is removed.
const PART_MAX_AGE: Duration = Duration::from_secs(10 * 60);

/// Why an icon is not available. The text is short and never contains the URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconError {
    Url,
    Scheme,
    Host,
    TooLarge,
    Format,
    Http,
    Network,
    Io,
}

impl std::fmt::Display for IconError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Url => "not a valid icon address",
            Self::Scheme => "icons are only loaded over HTTPS",
            Self::Host => "icon host is not allowed",
            Self::TooLarge => "icon is larger than the limit",
            Self::Format => "icon is not a PNG, JPEG, WebP or GIF image",
            Self::Http => "the icon server answered with an error",
            Self::Network => "the icon could not be downloaded",
            Self::Io => "the icon cache could not be written",
        })
    }
}

/// `Ok` only for an `https://` URL with no credentials and no explicit port, on an
/// allowlisted host (exact match, so `web.poecdn.com.example` is refused).
pub fn validate_url(raw: &str) -> Result<reqwest::Url, IconError> {
    if raw.is_empty() || raw.len() > MAX_URL_LEN {
        return Err(IconError::Url);
    }
    // Plain printable ASCII only: no backslash (browsers read it as a slash), no spaces or
    // control characters, no IDN spelled in Unicode.
    if raw
        .bytes()
        .any(|b| !(0x21..=0x7e).contains(&b) || b == b'\\')
    {
        return Err(IconError::Url);
    }
    let url = reqwest::Url::parse(raw).map_err(|_| IconError::Url)?;
    if url.scheme() != "https" {
        return Err(IconError::Scheme);
    }
    // The host as written: a percent-escaped host (`web%2Epoecdn.com`) is refused even
    // though the parser would decode it to the allowed name.
    let authority = raw
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(""))
        .unwrap_or("");
    if authority.contains('%') {
        return Err(IconError::Url);
    }
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return Err(IconError::Url);
    }
    match url.host_str() {
        Some(host) if ALLOWED_HOSTS.contains(&host) => Ok(url),
        _ => Err(IconError::Host),
    }
}

/// Name of the cache file of `url`: the SHA-256 of the URL, hex.
pub fn cache_key(url: &str) -> String {
    Sha256::digest(url.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Refuses a body larger than [`MAX_ICON_BYTES`].
pub fn check_size(len: usize) -> Result<(), IconError> {
    if len > MAX_ICON_BYTES {
        Err(IconError::TooLarge)
    } else {
        Ok(())
    }
}

/// The MIME type of a raster image, from its first bytes. `None` for anything else
/// (SVG, HTML and other formats that can run script are never shown).
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

/// `data:` URL of an image, as the frontend shows it (`img-src data:` is already allowed).
pub fn data_url(bytes: &[u8], mime: &str) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// The files to remove, oldest first, so that the rest fits in `cap` bytes.
/// Input: `(name, size, last modified)` of every cache file.
pub fn plan_eviction(files: &[(String, u64, SystemTime)], cap: u64) -> Vec<String> {
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    if total <= cap {
        return Vec::new();
    }
    let mut by_age: Vec<&(String, u64, SystemTime)> = files.iter().collect();
    by_age.sort_by_key(|(_, _, modified)| *modified);
    let mut remove = Vec::new();
    for (name, size, _) in by_age {
        if total <= cap {
            break;
        }
        total -= size;
        remove.push(name.clone());
    }
    remove
}

/// Disk cache of game icons under the app cache dir (`<cache>/icons/`).
pub struct IconCache {
    dir: PathBuf,
    client: reqwest::Client,
}

/// The HTTP client of [`IconCache`]: short timeouts, no redirects, no cookies or credentials.
fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!(
            "exiled/",
            env!("CARGO_PKG_VERSION"),
            " (+https://exiled.denilsonlehner.com)"
        ))
        .build()
        .expect("valid reqwest client")
}

/// One GET of an icon: refuses a non-2xx answer (a redirect included), a body over
/// [`MAX_ICON_BYTES`] (checked as it streams, so a server that sends no length is cut off)
/// and anything that is not a raster image. Returns the bytes and their MIME type.
pub(crate) async fn download(
    client: &reqwest::Client,
    url: &reqwest::Url,
) -> Result<(Vec<u8>, &'static str), IconError> {
    let mut res = client
        .get(url.clone())
        .send()
        .await
        .map_err(|_| IconError::Network)?;
    if !res.status().is_success() {
        return Err(IconError::Http);
    }
    if let Some(len) = res.content_length() {
        check_size(usize::try_from(len).unwrap_or(usize::MAX))?;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| IconError::Network)? {
        bytes.extend_from_slice(&chunk);
        check_size(bytes.len())?;
    }
    let mime = image_mime(&bytes).ok_or(IconError::Format)?;
    Ok((bytes, mime))
}

/// Marks a cache file as just used, so eviction removes the least recently used first.
fn touch(path: &Path) {
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

impl IconCache {
    pub fn new(cache_dir: &Path) -> Self {
        Self {
            dir: cache_dir.join("icons"),
            client: client(),
        }
    }

    /// The icon at `raw` as a `data:` URL. A cache hit is read (and marked used); otherwise
    /// the icon is downloaded, checked and stored. A failed write never hides the icon.
    pub async fn get(&self, raw: &str) -> Result<String, IconError> {
        let url = validate_url(raw)?;
        let path = self.dir.join(cache_key(url.as_str()));
        if let Ok(bytes) = fs::read(&path) {
            if bytes.len() <= MAX_ICON_BYTES
                && let Some(mime) = image_mime(&bytes)
            {
                touch(&path);
                return Ok(data_url(&bytes, mime));
            }
            let _ = fs::remove_file(&path);
        }
        let (bytes, mime) = download(&self.client, &url).await?;
        let _ = self.store(&path, &bytes);
        Ok(data_url(&bytes, mime))
    }

    fn store(&self, path: &Path, bytes: &[u8]) -> Result<(), IconError> {
        fs::create_dir_all(&self.dir).map_err(|_| IconError::Io)?;
        let tmp = path.with_extension("part");
        fs::write(&tmp, bytes).map_err(|_| IconError::Io)?;
        fs::rename(&tmp, path).map_err(|_| IconError::Io)?;
        self.evict(MAX_CACHE_BYTES);
        Ok(())
    }

    /// Best effort, file by file: an entry that cannot be read or removed is skipped. Stale
    /// `.part` files go; the rest is trimmed to `cap`, least recently used first.
    fn evict(&self, cap: u64) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            if name.ends_with(".part") {
                if modified.elapsed().is_ok_and(|age| age > PART_MAX_AGE) {
                    let _ = fs::remove_file(entry.path());
                }
                continue;
            }
            files.push((name, meta.len(), modified));
        }
        for name in plan_eviction(&files, cap) {
            let _ = fs::remove_file(self.dir.join(name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str =
        "https://web.poecdn.com//gen/image/WzI1LDE0/ad7c366789/CurrencyAddModToRare.png";

    #[test]
    fn allowlist_accepts_the_cdn_over_https() {
        assert!(validate_url(GOOD).is_ok());
        assert!(validate_url("https://WEB.poecdn.com/a.png").is_ok());
    }

    #[test]
    fn allowlist_refuses_other_schemes_hosts_and_tricks() {
        assert_eq!(
            validate_url("http://web.poecdn.com/a.png"),
            Err(IconError::Scheme)
        );
        assert_eq!(validate_url("file:///etc/passwd"), Err(IconError::Scheme));
        assert_eq!(validate_url("javascript:alert(1)"), Err(IconError::Scheme));
        assert_eq!(
            validate_url("https://example.com/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://web.poecdn.com.example.com/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://poecdn.com/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://web.poecdn.com./a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://evil.test/web.poecdn.com/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://user@web.poecdn.com/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https://web.poecdn.com:8443/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(validate_url("not a url"), Err(IconError::Url));
        assert_eq!(validate_url(""), Err(IconError::Url));
    }

    #[test]
    fn allowlist_refuses_overlong_urls() {
        let long = format!("https://web.poecdn.com/{}", "a".repeat(MAX_URL_LEN));
        assert_eq!(validate_url(&long), Err(IconError::Url));
    }

    #[test]
    fn size_cap_is_inclusive_at_the_limit() {
        assert_eq!(check_size(MAX_ICON_BYTES), Ok(()));
        assert_eq!(check_size(MAX_ICON_BYTES + 1), Err(IconError::TooLarge));
    }

    #[test]
    fn eviction_keeps_the_cache_under_its_cap_oldest_first() {
        let t = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        let files = vec![
            ("new".to_string(), 40, t(30)),
            ("old".to_string(), 40, t(10)),
            ("mid".to_string(), 40, t(20)),
        ];
        assert_eq!(plan_eviction(&files, 120), Vec::<String>::new());
        assert_eq!(plan_eviction(&files, 80), vec!["old".to_string()]);
        assert_eq!(
            plan_eviction(&files, 40),
            vec!["old".to_string(), "mid".to_string()]
        );
    }

    #[test]
    fn only_raster_images_are_accepted() {
        assert_eq!(image_mime(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(
            image_mime(b"RIFF\x00\x00\x00\x00WEBPVP8 "),
            Some("image/webp")
        );
        assert_eq!(image_mime(b"GIF89a...."), Some("image/gif"));
        assert_eq!(
            image_mime(b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>"),
            None
        );
        assert_eq!(image_mime(b"<html>"), None);
        assert_eq!(image_mime(b""), None);
    }

    #[test]
    fn cache_name_is_the_sha256_of_the_url() {
        let key = cache_key(GOOD);
        assert_eq!(key.len(), 64);
        assert!(
            key.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_eq!(key, cache_key(GOOD));
        assert_ne!(key, cache_key("https://web.poecdn.com/other.png"));
        assert_eq!(
            cache_key(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn data_url_carries_the_mime_and_base64() {
        assert_eq!(data_url(b"abc", "image/png"), "data:image/png;base64,YWJj");
        assert_eq!(data_url(b"", "image/gif"), "data:image/gif;base64,");
    }
}

#[cfg(test)]
mod url_tricks {
    use super::*;

    #[test]
    fn idn_and_punycode_hosts_are_not_the_cdn() {
        assert_eq!(
            validate_url("https://wéb.poecdn.com/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https://xn--bcher-kva.example/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://web.poecdn.com.xn--bcher-kva.example/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://xn--bcher-kva.com/a.png"),
            Err(IconError::Host)
        );
    }

    #[test]
    fn ip_literals_are_refused() {
        assert_eq!(
            validate_url("https://127.0.0.1/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(
            validate_url("https://2130706433/a.png"),
            Err(IconError::Host)
        );
        assert_eq!(validate_url("https://[::1]/a.png"), Err(IconError::Host));
        assert_eq!(
            validate_url("https://[::ffff:198.51.100.7]/a.png"),
            Err(IconError::Host)
        );
    }

    #[test]
    fn backslash_tricks_are_refused() {
        assert_eq!(
            validate_url("https://web.poecdn.com\\@evil.test/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https://evil.test\\web.poecdn.com/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https:\\\\evil.test/web.poecdn.com/a.png"),
            Err(IconError::Url)
        );
    }

    #[test]
    fn percent_encoded_hosts_are_refused_even_when_they_decode_to_the_cdn() {
        assert_eq!(
            validate_url("https://web%2Epoecdn%2Ecom/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https://%77eb.poecdn.com/a.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https://evil.test%2F@web.poecdn.com/a.png"),
            Err(IconError::Url)
        );
        assert!(validate_url("https://web.poecdn.com/gen/image/%20a.png").is_ok());
    }

    #[test]
    fn spaces_and_control_characters_are_refused() {
        assert_eq!(
            validate_url("https://web.poecdn.com/a b.png"),
            Err(IconError::Url)
        );
        assert_eq!(
            validate_url("https://web.poecdn.com/a\n.png"),
            Err(IconError::Url)
        );
    }
}

#[cfg(test)]
mod http_tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    /// A local server that answers one connection per canned response, then stops.
    fn serve(responses: Vec<Vec<u8>>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind localhost");
        let port = listener.local_addr().expect("address").port();
        std::thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(&response);
                let _ = stream.flush();
            }
        });
        port
    }

    /// A response without Content-Length, read until the close: a server that streams.
    fn streamed(body: &[u8]) -> Vec<u8> {
        let mut out =
            b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: image/png\r\n\r\n".to_vec();
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn streaming_cap_sniffing_and_redirects_over_http() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&[0u8; 64]);
        let port = serve(vec![
            streamed(&vec![b'a'; MAX_ICON_BYTES + 1]),
            streamed(b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>"),
            streamed(&png),
            b"HTTP/1.1 302 Found\r\nLocation: https://example.com/\r\nConnection: close\r\n\r\n"
                .to_vec(),
        ]);
        let url = reqwest::Url::parse(&format!("http://127.0.0.1:{port}/icon.png")).expect("url");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let client = client();
            let too_big = download(&client, &url).await;
            assert_eq!(too_big, Err(IconError::TooLarge));
            let svg = download(&client, &url).await;
            assert_eq!(svg, Err(IconError::Format));
            let (bytes, mime) = download(&client, &url).await.expect("png");
            assert_eq!(mime, "image/png");
            assert_eq!(bytes.len(), png.len());
            let redirect = download(&client, &url).await;
            assert_eq!(redirect, Err(IconError::Http));
        });
    }
}
