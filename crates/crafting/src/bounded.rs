//! Hard wall-clock bounds for a plan that runs on another thread (the Craft view's
//! `craft_plan`): whatever the run is doing (loading data, waiting for prices, a solver
//! that overruns its time budget, a lock that never frees), the caller gets an answer.
//!
//! The run marks when its bounded part starts ([`Watch::start_work`]) and when it ends
//! ([`Watch::finish`], or [`Finished`] on drop, so a panic ends it too). [`Watch::wait`]
//! blocks the caller's thread until the run ends, is cancelled or runs out of time; on
//! cancel or timeout the cancel flag is set and the run gets a short grace period to hand
//! back what it priced so far before the caller gives up on it. No async runtime needed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long each phase of a run may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Before the bounded work starts (loading data, prices).
    pub prepare: Duration,
    /// The bounded work itself (the planner's time budget plus a margin).
    pub work: Duration,
    /// After a cancel or a timeout, how long the run may still finish on its own (it
    /// returns its partial result then).
    pub grace: Duration,
    /// How often the flags are read.
    pub poll: Duration,
}

impl Limits {
    /// The longest [`Watch::wait`] can block: every phase plus one poll.
    pub fn max_wait(&self) -> Duration {
        self.prepare + self.work + self.grace + self.poll
    }
}

/// How a watched run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The run finished (with a result, an error or a panic): read its result.
    Finished,
    /// Cancelled and still running after the grace period.
    Cancelled,
    /// Out of time and still running after the grace period; `preparing` when the
    /// bounded work never started.
    TimedOut { preparing: bool },
}

/// The shared state between a run and the thread that waits for it.
#[derive(Debug)]
pub struct Watch {
    cancel: Arc<AtomicBool>,
    done: AtomicBool,
    work_started: Mutex<Option<Instant>>,
}

impl Watch {
    pub fn new(cancel: Arc<AtomicBool>) -> Arc<Self> {
        Arc::new(Self {
            cancel,
            done: AtomicBool::new(false),
            work_started: Mutex::new(None),
        })
    }

    /// The cancel flag the run passes on to the planner.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// The bounded work starts now: from here [`Limits::work`] applies.
    pub fn start_work(&self) {
        let mut started = self
            .work_started
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        started.get_or_insert_with(Instant::now);
    }

    /// The run ended (any outcome).
    pub fn finish(&self) {
        self.done.store(true, Ordering::SeqCst);
    }

    /// Blocks until the run ends, is cancelled or runs out of time, at most
    /// [`Limits::max_wait`]. On a timeout the cancel flag is set, so the run stops too.
    pub fn wait(&self, limits: &Limits) -> Ended {
        let started = Instant::now();
        let mut stopping: Option<(Instant, Ended)> = None;
        loop {
            if self.done.load(Ordering::SeqCst) {
                return Ended::Finished;
            }
            let now = Instant::now();
            if stopping.is_none() {
                let work = *self
                    .work_started
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let why = if self.cancelled() {
                    Some(Ended::Cancelled)
                } else {
                    match work {
                        Some(at) if now.duration_since(at) >= limits.work => {
                            Some(Ended::TimedOut { preparing: false })
                        }
                        None if now.duration_since(started) >= limits.prepare => {
                            Some(Ended::TimedOut { preparing: true })
                        }
                        _ => None,
                    }
                };
                if let Some(why) = why {
                    self.cancel.store(true, Ordering::SeqCst);
                    stopping = Some((now, why));
                }
            }
            if let Some((at, why)) = stopping
                && now.duration_since(at) >= limits.grace
            {
                return why;
            }
            std::thread::sleep(limits.poll);
        }
    }
}

/// Calls [`Watch::finish`] when dropped: the run's future or thread ends the watch on any
/// path, a panic included.
#[derive(Debug)]
pub struct Finished(pub Arc<Watch>);

impl Drop for Finished {
    fn drop(&mut self) {
        self.0.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(prepare: u64, work: u64, grace: u64) -> Limits {
        Limits {
            prepare: Duration::from_millis(prepare),
            work: Duration::from_millis(work),
            grace: Duration::from_millis(grace),
            poll: Duration::from_millis(5),
        }
    }

    fn watch() -> Arc<Watch> {
        Watch::new(Arc::new(AtomicBool::new(false)))
    }

    #[test]
    fn a_run_that_finishes_is_finished() {
        let w = watch();
        let run = {
            let w = w.clone();
            std::thread::spawn(move || {
                let _end = Finished(w.clone());
                w.start_work();
                std::thread::sleep(Duration::from_millis(30));
            })
        };
        assert_eq!(w.wait(&limits(5_000, 5_000, 100)), Ended::Finished);
        assert!(!w.cancelled());
        run.join().unwrap();
    }

    #[test]
    fn a_run_that_never_ends_times_out_while_preparing() {
        // The Craft view's hang: the run blocks before planning (a lock never freed).
        let w = watch();
        let l = limits(80, 5_000, 40);
        let t = Instant::now();
        assert_eq!(w.wait(&l), Ended::TimedOut { preparing: true });
        assert!(t.elapsed() < l.max_wait() + Duration::from_millis(200));
        assert!(w.cancelled(), "the run is told to stop");
    }

    #[test]
    fn work_past_its_budget_times_out() {
        let w = watch();
        w.start_work();
        let l = limits(5_000, 60, 40);
        let t = Instant::now();
        assert_eq!(w.wait(&l), Ended::TimedOut { preparing: false });
        let took = t.elapsed();
        assert!(took >= Duration::from_millis(100), "{took:?}");
        assert!(took < Duration::from_millis(600), "{took:?}");
    }

    #[test]
    fn cancel_ends_the_wait_after_the_grace_period() {
        let w = watch();
        let flag = w.cancel_flag();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            flag.store(true, Ordering::SeqCst);
        });
        let t = Instant::now();
        assert_eq!(w.wait(&limits(5_000, 5_000, 50)), Ended::Cancelled);
        assert!(t.elapsed() < Duration::from_secs(1));
        canceller.join().unwrap();
    }

    #[test]
    fn a_cancelled_run_that_returns_in_the_grace_period_keeps_its_result() {
        let w = watch();
        let run = {
            let w = w.clone();
            std::thread::spawn(move || {
                let _end = Finished(w.clone());
                while !w.cancelled() {
                    std::thread::sleep(Duration::from_millis(2));
                }
                // Hands back what it priced so far.
            })
        };
        w.cancel_flag().store(true, Ordering::SeqCst);
        assert_eq!(w.wait(&limits(5_000, 5_000, 2_000)), Ended::Finished);
        run.join().unwrap();
    }

    #[test]
    fn a_panicking_run_still_finishes() {
        let w = watch();
        let run = {
            let w = w.clone();
            std::thread::spawn(move || {
                let _end = Finished(w);
                panic!("planner bug");
            })
        };
        assert_eq!(w.wait(&limits(5_000, 5_000, 100)), Ended::Finished);
        assert!(run.join().is_err());
    }
}
