//! A small file logger for the [`log`] facade, so the app's `log::warn!` and friends land
//! somewhere the player can find and send.
//!
//! - One line per record: `2026-11-29T12:34:56.789Z WARN exiled_lib: message`, UTC.
//! - Size-capped rotation: when the file would pass [`Config::max_bytes`], it becomes
//!   `<name>.1` (replacing the previous one) and a new file starts, so at most two files
//!   of `max_bytes` each are kept.
//! - Records from [`Config::own_targets`] are kept at [`Config::level`]; everything else
//!   (Tauri, HTTP crates) is capped at `Warn`, so `Debug` never dumps third-party request
//!   details.
//!
//! What gets logged is up to the callers: never clipboard text that is not an item, never
//! tokens or keys (see CLAUDE.md). This crate only writes what it is given.
//!
//! No Tauri and no dependency beyond `log`, so it is tested on Linux CI.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{LevelFilter, Log, Metadata, Record};

/// Environment variable that overrides the default level (`error`, `warn`, `info`,
/// `debug`, `trace` or `off`).
pub const LEVEL_ENV: &str = "EXILED_LOG";

/// Target of the records that must be on the disk when `log` returns (the periodic
/// resource line, `sysmon`): the machine may be powered off right after, and an unbuffered
/// write still sits in the system's cache. Only these records pay for the sync.
pub const DURABLE_TARGET: &str = "exiled_lib::diag";

/// Default size cap of each log file: 1 MiB.
pub const DEFAULT_MAX_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Config {
    /// Directory of the log files; created if missing.
    pub dir: PathBuf,
    /// File name, e.g. `exiled.log`; the rotated file is `exiled.log.1`.
    pub file_name: String,
    /// Size cap of each file, in bytes.
    pub max_bytes: u64,
    /// Level of the records from `own_targets`.
    pub level: LevelFilter,
    /// Crate names whose records follow `level` (a target matches when it is the name or
    /// starts with `name::`). Other targets are capped at `Warn`.
    pub own_targets: Vec<String>,
}

/// Level from the value of [`LEVEL_ENV`]: `Info` when unset, empty or unknown.
pub fn level_from_env(value: Option<&str>) -> LevelFilter {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .and_then(|v| v.parse().ok())
        .unwrap_or(LevelFilter::Info)
}

/// Installs a [`FileLogger`] as the global logger and returns the path of the log file.
/// Fails when the directory or the file cannot be created, or when a logger is already
/// installed.
pub fn init(config: Config) -> io::Result<PathBuf> {
    let logger = FileLogger::new(config)?;
    let path = logger.path().to_path_buf();
    let max = logger.max_level();
    let logger: &'static FileLogger = Box::leak(Box::new(logger));
    log::set_logger(logger).map_err(|e| io::Error::other(e.to_string()))?;
    log::set_max_level(max);
    Ok(path)
}

/// Logs panics at `Error` before the previous hook runs, as one line with `context` (the
/// app version and [`os_description`], so the line stands alone even after the startup
/// line rotated out), the thread, the location and the message with quoted text removed
/// ([`redact`]). With `panic = "abort"` in release, this is the only trace a crash
/// leaves; the file is unbuffered, so the line is on disk before the abort.
pub fn install_panic_hook(context: String) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        let thread = std::thread::current();
        log::error!(
            target: "panic",
            "{}",
            panic_line(
                &context,
                thread.name(),
                location.as_deref(),
                panic_message(info.payload())
            )
        );
        previous(info);
    }));
}

/// The crash line written by the panic hook.
pub fn panic_line(
    context: &str,
    thread: Option<&str>,
    location: Option<&str>,
    message: &str,
) -> String {
    format!(
        "crash in {context}: thread '{}' panicked at {}: {}",
        thread.unwrap_or("<unnamed>"),
        location.unwrap_or("<unknown location>"),
        redact(message)
    )
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("<non-text panic payload>")
}

/// Longest panic message kept, in characters.
const MAX_MESSAGE_CHARS: usize = 300;

/// A panic message safe to log: text between backticks or double quotes is replaced by
/// `<redacted>` (std quotes the string it was slicing, `Debug` quotes strings, and either
/// could be clipboard text that is not an item), and the result is capped at
/// [`MAX_MESSAGE_CHARS`] characters. An unclosed quote redacts the rest.
pub fn redact(message: &str) -> String {
    // std's string slicing panics put the string last, after a backtick, and that string
    // may itself hold backticks: drop everything from the first one.
    let slicing = ["byte index ", "begin <= end", "failed to slice string"]
        .iter()
        .any(|p| message.starts_with(p));
    if slicing && let Some(at) = message.find('`') {
        return cap(format!("{}`<redacted>`", &message[..at]));
    }
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut chars = message.chars();
    while let Some(c) = chars.next() {
        match quote {
            None if c == '`' || c == '"' => {
                quote = Some(c);
                out.push(c);
                out.push_str("<redacted>");
            }
            None => out.push(c),
            Some(q) if c == q => {
                quote = None;
                out.push(c);
            }
            // `Debug` escapes quotes inside strings: `\"` does not end the string.
            Some('"') if c == '\\' => {
                chars.next();
            }
            Some(_) => {}
        }
    }
    cap(out)
}

fn cap(mut text: String) -> String {
    if text.chars().count() > MAX_MESSAGE_CHARS {
        text = text.chars().take(MAX_MESSAGE_CHARS).collect();
        text.push('…');
    }
    text
}

/// The operating system for the log, e.g. `Windows 11 (10.0.26100) x86_64`. Elsewhere
/// only the OS family and architecture, e.g. `linux x86_64`.
pub fn os_description() -> String {
    let arch = std::env::consts::ARCH;
    match windows_version() {
        Some((major, minor, build)) => {
            let name = match (major, build) {
                (10, b) if b >= 22_000 => "Windows 11",
                (10, _) => "Windows 10",
                _ => "Windows",
            };
            format!("{name} ({major}.{minor}.{build}) {arch}")
        }
        None => format!("{} {arch}", std::env::consts::OS),
    }
}

/// (major, minor, build) from `RtlGetVersion`, which, unlike `GetVersionEx`, reports the
/// real version without an application manifest. No dependency: one ntdll function.
#[cfg(windows)]
fn windows_version() -> Option<(u32, u32, u32)> {
    /// `RTL_OSVERSIONINFOW`.
    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }

    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }

    let mut info = OsVersionInfo {
        size: std::mem::size_of::<OsVersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: `info` is a valid, writable `RTL_OSVERSIONINFOW` with its size field set,
    // as RtlGetVersion requires; it only writes within that struct and always succeeds.
    let status = unsafe { RtlGetVersion(&mut info) };
    (status == 0).then_some((info.major, info.minor, info.build))
}

#[cfg(not(windows))]
fn windows_version() -> Option<(u32, u32, u32)> {
    None
}

pub struct FileLogger {
    level: LevelFilter,
    own_targets: Vec<String>,
    max_bytes: u64,
    path: PathBuf,
    rotated: PathBuf,
    out: Mutex<Output>,
    /// Puts a record on the disk ([`DURABLE_TARGET`]); a field so a test can hold it.
    sync: Box<SyncStep>,
}

type SyncStep = dyn Fn(&File) + Send + Sync;

struct Output {
    file: Option<File>,
    size: u64,
}

impl FileLogger {
    pub fn new(config: Config) -> io::Result<Self> {
        fs::create_dir_all(&config.dir)?;
        let path = config.dir.join(&config.file_name);
        let rotated = config.dir.join(format!("{}.1", config.file_name));
        let (file, size) = open(&path)?;
        Ok(Self {
            level: config.level,
            own_targets: config.own_targets,
            max_bytes: config.max_bytes.max(1),
            path,
            rotated,
            out: Mutex::new(Output {
                file: Some(file),
                size,
            }),
            sync: Box::new(|file| {
                let _ = file.sync_data();
            }),
        })
    }

    /// Replaces the step that syncs a durable record (tests).
    #[cfg(test)]
    fn with_sync(mut self, sync: impl Fn(&File) + Send + Sync + 'static) -> Self {
        self.sync = Box::new(sync);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Highest level any target can reach, for [`log::set_max_level`].
    pub fn max_level(&self) -> LevelFilter {
        // Other targets are capped below `level`, so `level` is the highest.
        self.level
    }

    fn level_for(&self, target: &str) -> LevelFilter {
        let own = self.own_targets.iter().any(|name| {
            target == name
                || target
                    .strip_prefix(name.as_str())
                    .is_some_and(|rest| rest.starts_with("::"))
        });
        if own {
            self.level
        } else {
            self.level.min(LevelFilter::Warn)
        }
    }

    fn write_line(&self, line: &str, durable: bool) {
        // The disk sync of a durable record runs on a clone of the handle after the lock
        // is released: a slow disk delays the thread that asked for the sync, never the
        // others that log. A rotation in between renames the file the clone points to,
        // which the sync does not mind; a failed clone or sync only skips the sync.
        let to_sync = self.write_locked(line, durable);
        if let Some(file) = to_sync {
            (self.sync)(&file);
        }
    }

    /// Writes `line` under the lock; for a `durable` one, a clone of the handle it went to.
    fn write_locked(&self, line: &str, durable: bool) -> Option<File> {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let len = line.len() as u64;
        if out.size > 0 && out.size + len > self.max_bytes {
            // Close before renaming (Windows refuses to rename an open file).
            out.file = None;
            out.size = 0;
            if fs::rename(&self.path, &self.rotated).is_err() {
                // Keep the cap: start the current file over instead of growing it.
                match truncate(&self.path) {
                    Ok(file) => out.file = Some(file),
                    // Nowhere to report it; try again on the next record.
                    Err(_) => return None,
                }
            }
        }
        if out.file.is_none() {
            match open(&self.path) {
                Ok((file, size)) => {
                    out.file = Some(file);
                    out.size = size;
                }
                // Nowhere to report it; try again on the next record.
                Err(_) => return None,
            }
        }
        let file = out.file.as_mut()?;
        file.write_all(line.as_bytes()).ok()?;
        let clone = if durable { file.try_clone().ok() } else { None };
        out.size += len;
        clone
    }
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level_for(metadata.target())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {}: {}\n",
            format_utc(SystemTime::now()),
            record.level(),
            record.target(),
            record.args()
        );
        self.write_line(&line, record.target() == DURABLE_TARGET);
    }

    fn flush(&self) {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(file) = out.file.as_mut() {
            let _ = file.flush();
        }
    }
}

fn open(path: &Path) -> io::Result<(File, u64)> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let size = file.metadata()?.len();
    Ok((file, size))
}

fn truncate(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .truncate(true)
        .create(true)
        .open(path)
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ` in UTC. Times before 1970 print as the epoch.
pub fn format_utc(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        since.subsec_millis()
    )
}

/// Days since 1970-01-01 → (year, month, day), proleptic Gregorian (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use log::Level;
    use std::time::Duration;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("exiled-file-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn config(dir: &Path, max_bytes: u64, level: LevelFilter) -> Config {
        Config {
            dir: dir.to_path_buf(),
            file_name: "exiled.log".into(),
            max_bytes,
            level,
            own_targets: vec!["exiled_lib".into(), "pricing".into()],
        }
    }

    fn emit(logger: &FileLogger, level: Level, target: &str, msg: &str) {
        logger.log(
            &Record::builder()
                .level(level)
                .target(target)
                .args(format_args!("{msg}"))
                .build(),
        );
    }

    #[test]
    fn a_slow_durable_sync_never_holds_up_another_thread_that_logs() {
        use std::sync::Arc;
        use std::sync::mpsc::{channel, sync_channel};
        let dir = temp_dir("slow-sync");
        let (entered_tx, entered) = sync_channel::<()>(1);
        let (release, release_rx) = channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let logger = Arc::new(
            FileLogger::new(config(&dir, 1 << 20, LevelFilter::Info))
                .unwrap()
                .with_sync(move |_| {
                    let _ = entered_tx.try_send(());
                    // The disk is "slow": this sync ends only when the test says so.
                    let _ = release_rx.lock().unwrap().recv();
                }),
        );
        let diag = {
            let logger = logger.clone();
            std::thread::spawn(move || emit(&logger, Level::Info, DURABLE_TARGET, "diag: slow"))
        };
        entered.recv().unwrap();
        // The sync is running now. Another thread's record must still be written.
        let (done_tx, done) = channel::<()>();
        let other = {
            let logger = logger.clone();
            std::thread::spawn(move || {
                emit(&logger, Level::Info, "exiled_lib", "from another thread");
                let _ = done_tx.send(());
            })
        };
        let finished = done.recv_timeout(Duration::from_secs(5)).is_ok();
        release.send(()).unwrap();
        diag.join().unwrap();
        other.join().unwrap();
        assert!(finished, "a log call waited for another thread's disk sync");
        let text = fs::read_to_string(logger.path()).unwrap();
        assert!(text.contains("diag: slow\n") && text.contains("from another thread\n"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_durable_record_is_written_like_any_other() {
        let dir = temp_dir("durable");
        let logger = FileLogger::new(config(&dir, 1 << 20, LevelFilter::Info)).unwrap();
        emit(&logger, Level::Info, DURABLE_TARGET, "diag: main_ms=1");
        emit(&logger, Level::Info, "exiled_lib", "plain");
        let text = fs::read_to_string(logger.path()).unwrap();
        assert!(
            text.contains("exiled_lib::diag: diag: main_ms=1\n"),
            "{text}"
        );
        assert!(text.contains("exiled_lib: plain\n"), "{text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn redacts_quoted_text_from_panic_messages() {
        // What std writes when slicing a string at a bad index.
        assert_eq!(
            redact(
                "byte index 3 is not a char boundary; it is inside 'é' (bytes 2..4) of `Rarity: Raré secret`"
            ),
            "byte index 3 is not a char boundary; it is inside 'é' (bytes 2..4) of `<redacted>`"
        );
        // `Debug` of a string, with an escaped quote inside.
        assert_eq!(
            redact(r#"called `Result::unwrap()` on an `Err` value: Parse("my \"password\" here")"#),
            "called `<redacted>` on an `<redacted>` value: Parse(\"<redacted>\")"
        );
        assert_eq!(redact("unclosed `secret text"), "unclosed `<redacted>");
        // A sliced string with backticks of its own still leaks nothing.
        assert_eq!(
            redact("byte index 9 is out of bounds of `a`b` secret` text`"),
            "byte index 9 is out of bounds of `<redacted>`"
        );
        assert_eq!(
            redact("begin <= end (4 <= 2) when slicing `x` y`z`"),
            "begin <= end (4 <= 2) when slicing `<redacted>`"
        );
        assert_eq!(
            redact("index out of bounds: the len is 3 but the index is 7"),
            "index out of bounds: the len is 3 but the index is 7"
        );
        let long = redact(&"x".repeat(1000));
        assert_eq!(long.chars().count(), MAX_MESSAGE_CHARS + 1);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn panic_line_has_context_location_and_no_quoted_text() {
        let line = panic_line(
            "exiled 0.3.0 on Windows 11 (10.0.26100) x86_64",
            Some("main"),
            Some("src/lib.rs:10:5"),
            "slice of `clipboard text`",
        );
        assert_eq!(
            line,
            "crash in exiled 0.3.0 on Windows 11 (10.0.26100) x86_64: thread 'main' panicked at src/lib.rs:10:5: slice of `<redacted>`"
        );
        assert!(
            panic_line("x", None, None, "m")
                .contains("thread '<unnamed>' panicked at <unknown location>")
        );
    }

    #[test]
    fn os_description_names_the_os_and_arch() {
        let os = os_description();
        assert!(os.ends_with(std::env::consts::ARCH), "{os}");
        #[cfg(not(windows))]
        assert!(os.starts_with(std::env::consts::OS), "{os}");
        #[cfg(windows)]
        assert!(os.starts_with("Windows"), "{os}");
    }

    #[test]
    fn level_from_env_defaults_to_info() {
        assert_eq!(level_from_env(None), LevelFilter::Info);
        assert_eq!(level_from_env(Some("")), LevelFilter::Info);
        assert_eq!(level_from_env(Some("loud")), LevelFilter::Info);
        assert_eq!(level_from_env(Some("debug")), LevelFilter::Debug);
        assert_eq!(level_from_env(Some(" DEBUG ")), LevelFilter::Debug);
        assert_eq!(level_from_env(Some("off")), LevelFilter::Off);
    }

    #[test]
    fn formats_utc_timestamps() {
        assert_eq!(format_utc(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        // 2024-02-29T23:59:59.123Z (leap day).
        let t = UNIX_EPOCH + Duration::from_millis(1_709_251_199_123);
        assert_eq!(format_utc(t), "2024-02-29T23:59:59.123Z");
        // 2000-03-01T00:00:00Z (century leap year boundary).
        let t = UNIX_EPOCH + Duration::from_secs(951_868_800);
        assert_eq!(format_utc(t), "2000-03-01T00:00:00.000Z");
    }

    #[test]
    fn writes_lines_and_filters_by_target() {
        let dir = temp_dir("filter");
        let logger = FileLogger::new(config(&dir, DEFAULT_MAX_BYTES, LevelFilter::Info)).unwrap();
        emit(&logger, Level::Warn, "exiled_lib", "hotkey taken");
        emit(&logger, Level::Info, "exiled_lib::settings", "loaded");
        emit(&logger, Level::Debug, "exiled_lib", "hidden debug");
        emit(
            &logger,
            Level::Info,
            "reqwest::connect",
            "hidden third party info",
        );
        emit(&logger, Level::Warn, "tao::platform", "third party warning");
        emit(&logger, Level::Info, "pricing_extra", "not ours");
        let text = fs::read_to_string(logger.path()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(
            lines[0].ends_with(" WARN  exiled_lib: hotkey taken"),
            "{}",
            lines[0]
        );
        assert!(lines[0].as_bytes()[4] == b'-' && lines[0].contains('T'));
        assert!(lines[1].ends_with(" INFO  exiled_lib::settings: loaded"));
        assert!(lines[2].ends_with(" WARN  tao::platform: third party warning"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn debug_level_applies_to_own_targets_only() {
        let dir = temp_dir("debug");
        let logger = FileLogger::new(config(&dir, DEFAULT_MAX_BYTES, LevelFilter::Debug)).unwrap();
        assert_eq!(logger.max_level(), LevelFilter::Debug);
        emit(&logger, Level::Debug, "pricing::trade", "own debug");
        emit(&logger, Level::Debug, "hyper::client", "third party debug");
        let text = fs::read_to_string(logger.path()).unwrap();
        assert!(text.contains("own debug"));
        assert!(!text.contains("third party debug"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_at_the_size_cap_and_keeps_two_files() {
        let dir = temp_dir("rotate");
        let logger = FileLogger::new(config(&dir, 200, LevelFilter::Info)).unwrap();
        for i in 0..30 {
            emit(
                &logger,
                Level::Warn,
                "exiled_lib",
                &format!("message number {i:02}"),
            );
        }
        let current = fs::read_to_string(dir.join("exiled.log")).unwrap();
        let rotated = fs::read_to_string(dir.join("exiled.log.1")).unwrap();
        assert!(current.len() <= 200, "{}", current.len());
        assert!(rotated.len() <= 200, "{}", rotated.len());
        assert!(current.contains("message number 29"));
        assert!(!current.contains("message number 00"));
        assert!(!rotated.contains("message number 00"));
        let files = fs::read_dir(&dir).unwrap().count();
        assert_eq!(files, 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appends_to_an_existing_file_and_counts_its_size() {
        let dir = temp_dir("append");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("exiled.log"), "x".repeat(150)).unwrap();
        let logger = FileLogger::new(config(&dir, 200, LevelFilter::Info)).unwrap();
        emit(
            &logger,
            Level::Warn,
            "exiled_lib",
            "this line does not fit in the 50 bytes left",
        );
        let rotated = fs::read_to_string(dir.join("exiled.log.1")).unwrap();
        assert_eq!(rotated, "x".repeat(150));
        let current = fs::read_to_string(dir.join("exiled.log")).unwrap();
        assert!(current.contains("does not fit"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_the_cap_when_rotation_fails() {
        let dir = temp_dir("rename-fails");
        // A non-empty directory where the rotated file goes makes the rename fail.
        fs::create_dir_all(dir.join("exiled.log.1").join("blocker")).unwrap();
        let logger = FileLogger::new(config(&dir, 200, LevelFilter::Info)).unwrap();
        for i in 0..30 {
            emit(
                &logger,
                Level::Warn,
                "exiled_lib",
                &format!("message number {i:02}"),
            );
        }
        let current = fs::read_to_string(dir.join("exiled.log")).unwrap();
        assert!(current.len() <= 200, "{}", current.len());
        assert!(current.contains("message number 29"));
        assert!(!current.contains("message number 00"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_longer_than_the_cap_is_still_written() {
        let dir = temp_dir("long");
        let logger = FileLogger::new(config(&dir, 10, LevelFilter::Info)).unwrap();
        emit(&logger, Level::Warn, "exiled_lib", "a long message");
        let current = fs::read_to_string(dir.join("exiled.log")).unwrap();
        assert!(current.contains("a long message"));
        let _ = fs::remove_dir_all(&dir);
    }
}
