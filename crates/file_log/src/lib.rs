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

/// Logs panics (message and location) at `Error` before the previous hook runs. With
/// `panic = "abort"` in release, this is the only trace a crash leaves.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!(target: "panic", "{info}");
        previous(info);
    }));
}

pub struct FileLogger {
    level: LevelFilter,
    own_targets: Vec<String>,
    max_bytes: u64,
    path: PathBuf,
    rotated: PathBuf,
    out: Mutex<Output>,
}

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
        })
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

    fn write_line(&self, line: &str) {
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
                    Err(_) => return,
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
                Err(_) => return,
            }
        }
        if let Some(file) = out.file.as_mut()
            && file.write_all(line.as_bytes()).is_ok()
        {
            out.size += len;
        }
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
        self.write_line(&line);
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
