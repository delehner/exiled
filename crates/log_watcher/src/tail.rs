//! Follows a growing text file from its end, read-only.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How much a [`Tailer`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailOptions {
    /// On the first read, start this many bytes before the end (at the next line start),
    /// to recover the current state (last zone, maybe the last level up). `0` = only new
    /// lines. History before that is never replayed.
    pub backfill_bytes: u64,
    /// At most this many bytes per poll; when the file grew more than that since the last
    /// poll, the older part is skipped.
    pub max_read_bytes: u64,
}

impl Default for TailOptions {
    fn default() -> Self {
        Self {
            backfill_bytes: 512 * 1024,
            max_read_bytes: 4 * 1024 * 1024,
        }
    }
}

/// An unfinished line (no newline yet) is kept for the next poll only up to this size;
/// beyond it, that line is dropped. Complete lines read in one poll are not limited here
/// (`max_read_bytes` bounds the whole read).
const MAX_LINE: usize = 64 * 1024;

/// Reads the lines appended to a file since the last poll.
///
/// The file is opened on each poll with shared read access and closed right after, so the
/// game can keep writing, rotating or deleting it. It is never written, truncated or
/// locked. A file that shrank, or was replaced (different creation time), is read again
/// from its start. A missing file is not an error: polls return no lines until it exists.
#[derive(Debug)]
pub struct Tailer {
    path: PathBuf,
    options: TailOptions,
    /// Next byte to read; `None` until the file was seen once.
    offset: Option<u64>,
    created: Option<SystemTime>,
    /// Bytes after the last newline, waiting for the rest of the line.
    partial: Vec<u8>,
    /// The next bytes read start in the middle of a line: drop up to the first newline.
    skip_to_newline: bool,
}

impl Tailer {
    pub fn new(path: impl Into<PathBuf>, options: TailOptions) -> Self {
        Self {
            path: path.into(),
            options,
            offset: None,
            created: None,
            partial: Vec::new(),
            skip_to_newline: false,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Complete lines appended since the last poll, without line endings. `Ok(None)` when
    /// the file does not exist (yet).
    pub fn poll(&mut self) -> io::Result<Option<Vec<String>>> {
        let mut file = match open_shared(&self.path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // Read the next file from its start: it is new content.
                if self.offset.is_some() {
                    self.reset(0);
                }
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        let meta = file.metadata()?;
        let len = meta.len();
        let created = meta.created().ok();

        let start = match self.offset {
            None => {
                let start = len.saturating_sub(self.options.backfill_bytes);
                self.created = created;
                self.reset(start);
                start
            }
            Some(offset) => {
                let replaced =
                    created.is_some() && self.created.is_some() && created != self.created;
                if replaced || len < offset {
                    self.created = created;
                    self.reset(0);
                    0
                } else {
                    offset
                }
            }
        };
        let start = if len - start > self.options.max_read_bytes {
            let skipped = len - self.options.max_read_bytes;
            self.reset(skipped);
            skipped
        } else {
            start
        };
        if self.skip_to_newline && start > 0 {
            // A seek that lands right after a newline cuts no line.
            file.seek(SeekFrom::Start(start - 1))?;
            let mut byte = [0u8; 1];
            file.read_exact(&mut byte)?;
            self.skip_to_newline = byte[0] != b'\n';
        }
        if len == start {
            return Ok(Some(Vec::new()));
        }

        file.seek(SeekFrom::Start(start))?;
        let mut buf = Vec::with_capacity((len - start) as usize);
        // Only up to the length seen now; later bytes come with the next poll.
        file.take(len - start).read_to_end(&mut buf)?;
        self.offset = Some(start + buf.len() as u64);
        Ok(Some(self.split_lines(&buf)))
    }

    fn reset(&mut self, offset: u64) {
        self.offset = Some(offset);
        self.partial.clear();
        self.skip_to_newline = offset > 0;
    }

    fn split_lines(&mut self, mut buf: &[u8]) -> Vec<String> {
        if self.skip_to_newline {
            match buf.iter().position(|&b| b == b'\n') {
                Some(i) => {
                    buf = &buf[i + 1..];
                    self.skip_to_newline = false;
                }
                None => return Vec::new(),
            }
        }
        let mut lines = Vec::new();
        for chunk in buf.split_inclusive(|&b| b == b'\n') {
            if chunk.last() != Some(&b'\n') {
                if self.partial.len() + chunk.len() > MAX_LINE {
                    self.partial.clear();
                    self.skip_to_newline = true;
                } else {
                    self.partial.extend_from_slice(chunk);
                }
                break;
            }
            let line = if self.partial.is_empty() {
                String::from_utf8_lossy(chunk).into_owned()
            } else {
                self.partial.extend_from_slice(chunk);
                let line = String::from_utf8_lossy(&self.partial).into_owned();
                self.partial.clear();
                line
            };
            lines.push(line.trim_end_matches(['\r', '\n']).to_owned());
        }
        lines
    }
}

/// Opens for reading only, letting the game (and anyone else) keep reading, writing,
/// renaming and deleting the file. `std` already uses this share mode on Windows; it is
/// spelled out so it never changes silently.
fn open_shared(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        options.share_mode(0x1 | 0x2 | 0x4);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_partial_lines_across_reads() {
        let mut t = Tailer::new("unused", TailOptions::default());
        assert_eq!(t.split_lines(b"one\r\ntw"), vec!["one"]);
        assert_eq!(t.split_lines(b"o\nthree"), vec!["two"]);
        assert_eq!(t.split_lines(b"\n"), vec!["three"]);
    }

    #[test]
    fn skips_the_cut_line_after_a_seek() {
        let mut t = Tailer::new("unused", TailOptions::default());
        t.reset(10);
        assert_eq!(t.split_lines(b"t of a line"), Vec::<String>::new());
        assert_eq!(t.split_lines(b"\nnext\n"), vec!["next"]);
    }

    #[test]
    fn drops_overlong_lines() {
        let mut t = Tailer::new("unused", TailOptions::default());
        let long = vec![b'x'; MAX_LINE + 1];
        assert!(t.split_lines(&long).is_empty());
        assert_eq!(t.split_lines(b"xx\nok\n"), vec!["ok"]);
    }
}
