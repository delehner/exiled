//! A local resource sampler: what the exiled process (and the WebView2 processes under it)
//! holds, as one log line. It exists to show, after a freeze of the whole PC, whether the
//! app was growing something (handles, threads, GDI/USER objects, memory, sockets) and
//! whether its main thread was still answering. Nothing leaves the machine: the line goes
//! to `exiled.log` only, and holds counts and sizes, never a name, a path or a window title.
//!
//! The sampler runs on a thread of its own and never waits for the main thread: the
//! main-thread check is a [`Ping`] the main thread answers when it can, so a stuck main
//! thread shows up as `main=STUCK <seconds>` instead of stopping the sampler.
//!
//! The collection is Windows only ([`collect`] returns an empty [`Sample`] elsewhere); the
//! line and the ping are plain code, tested on any system.

use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win;

/// How long a ping may stay unanswered before the line calls the main thread stuck.
pub const STUCK_AFTER: Duration = Duration::from_secs(3);

/// One look at the process. `None` is a value the system did not give (shown as `?`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sample {
    pub handles: Option<u32>,
    pub threads: Option<u32>,
    pub private_mb: Option<u64>,
    pub gdi: Option<u32>,
    pub user: Option<u32>,
    pub tcp_established: Option<u32>,
    pub tcp_other: Option<u32>,
    pub webview_procs: Option<u32>,
    pub webview_threads: Option<u32>,
    pub webview_mb: Option<u64>,
    pub commit_free_mb: Option<u64>,
    pub windows_visible: Option<u32>,
}

/// Looks at this process now (Windows); an empty sample elsewhere.
pub fn collect() -> Sample {
    #[cfg(windows)]
    {
        win::collect()
    }
    #[cfg(not(windows))]
    {
        Sample::default()
    }
}

fn field<T: std::fmt::Display>(name: &str, value: Option<T>) -> String {
    match value {
        Some(v) => format!("{name}={v}"),
        None => format!("{name}=?"),
    }
}

/// The log line (without the logger's own prefix): fixed order, `name=value` pairs.
pub fn line(sample: &Sample, main: &str) -> String {
    [
        main.to_owned(),
        field("handles", sample.handles),
        field("threads", sample.threads),
        field("private_mb", sample.private_mb),
        field("gdi", sample.gdi),
        field("user", sample.user),
        field("tcp_established", sample.tcp_established),
        field("tcp_other", sample.tcp_other),
        field("webview_procs", sample.webview_procs),
        field("webview_threads", sample.webview_threads),
        field("webview_mb", sample.webview_mb),
        field("commit_free_mb", sample.commit_free_mb),
        field("windows_visible", sample.windows_visible),
    ]
    .join(" ")
}

/// The main thread's answer to the last ping, as the line shows it: `main_ms=<n>` or
/// `main=STUCK <seconds>s` (`pending`: how long the open ping waits).
pub fn main_label(answered: Option<Duration>, pending: Option<Duration>) -> String {
    match (pending, answered) {
        (Some(wait), _) if wait >= STUCK_AFTER => format!("main=STUCK {}s", wait.as_secs()),
        (_, Some(rtt)) => format!("main_ms={}", rtt.as_millis()),
        _ => "main_ms=?".to_owned(),
    }
}

/// A round trip to the thread that answers it (the main thread): the sampler asks
/// ([`Ping::begin`]), the main thread answers ([`Ping::finish`]) whenever it gets to it.
#[derive(Debug, Default)]
pub struct Ping {
    inner: Mutex<PingState>,
}

#[derive(Debug, Default)]
struct PingState {
    since: Option<Instant>,
    last: Option<Duration>,
}

impl Ping {
    fn state(&self) -> std::sync::MutexGuard<'_, PingState> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Opens a ping at `now`; `false` when one is still open (an unanswered one is never
    /// stacked under a new one, so a stuck thread never queues more work).
    pub fn begin(&self, now: Instant) -> bool {
        let mut s = self.state();
        if s.since.is_some() {
            return false;
        }
        s.since = Some(now);
        true
    }

    /// The answer, at `now`: closes the ping and keeps its round trip.
    pub fn finish(&self, now: Instant) {
        let mut s = self.state();
        if let Some(since) = s.since.take() {
            s.last = Some(now.saturating_duration_since(since));
        }
    }

    /// How long the open ping has waited at `now`.
    pub fn pending(&self, now: Instant) -> Option<Duration> {
        self.state()
            .since
            .map(|since| now.saturating_duration_since(since))
    }

    /// The round trip of the last answered ping.
    pub fn last(&self) -> Option<Duration> {
        self.state().last
    }

    /// The line's main-thread field at `now`.
    pub fn label(&self, now: Instant) -> String {
        main_label(self.last(), self.pending(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_has_every_field_in_a_fixed_order_and_no_text_of_the_player() {
        let sample = Sample {
            handles: Some(312),
            threads: Some(58),
            private_mb: Some(210),
            gdi: Some(140),
            user: Some(90),
            tcp_established: Some(3),
            tcp_other: Some(1),
            webview_procs: Some(9),
            webview_threads: Some(210),
            webview_mb: Some(950),
            commit_free_mb: Some(8123),
            windows_visible: Some(2),
        };
        assert_eq!(
            line(&sample, "main_ms=1"),
            "main_ms=1 handles=312 threads=58 private_mb=210 gdi=140 user=90 \
             tcp_established=3 tcp_other=1 webview_procs=9 webview_threads=210 \
             webview_mb=950 commit_free_mb=8123 windows_visible=2"
        );
    }

    #[test]
    fn a_value_the_system_did_not_give_shows_as_a_question_mark() {
        let text = line(&Sample::default(), "main_ms=?");
        assert!(text.contains("handles=? "));
        assert!(text.ends_with("windows_visible=?"));
    }

    #[test]
    fn a_ping_the_main_thread_never_answers_makes_the_line_say_stuck() {
        let ping = Ping::default();
        let t0 = Instant::now();
        assert!(ping.begin(t0));
        // Not stuck yet.
        assert_eq!(ping.label(t0 + Duration::from_secs(1)), "main_ms=?");
        // Still open later: the sampler is alive and says so.
        assert_eq!(ping.label(t0 + Duration::from_secs(13)), "main=STUCK 13s");
        // A stuck thread never gets a second ping stacked on the first.
        assert!(!ping.begin(t0 + Duration::from_secs(10)));
        assert_eq!(ping.label(t0 + Duration::from_secs(20)), "main=STUCK 20s");
    }

    #[test]
    fn an_answered_ping_gives_its_round_trip_and_frees_the_next() {
        let ping = Ping::default();
        let t0 = Instant::now();
        assert!(ping.begin(t0));
        ping.finish(t0 + Duration::from_millis(7));
        assert_eq!(ping.label(t0 + Duration::from_secs(10)), "main_ms=7");
        assert!(ping.begin(t0 + Duration::from_secs(10)));
        // A late answer of a stuck thread closes it again, and the line recovers.
        ping.finish(t0 + Duration::from_secs(40));
        assert_eq!(ping.label(t0 + Duration::from_secs(41)), "main_ms=30000");
    }
}
