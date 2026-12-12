//! Client-side rate limiter for the trade API.
//!
//! The server describes its limits in headers on every response:
//!
//! ```text
//! X-Rate-Limit-Rules: Ip
//! X-Rate-Limit-Ip: 5:10:60,15:60:300        (max hits : period s : penalty s)
//! X-Rate-Limit-Ip-State: 1:10:0,1:60:0      (current hits : period s : active penalty s)
//! ```
//!
//! Before each request we check every known rule against both our own send history and the
//! last state the server reported (which also counts other tools on the same IP). If one
//! more request would exceed a rule, we refuse locally instead of sending. A 429 or an
//! active penalty blocks the policy until `Retry-After` (or the penalty) has passed.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use reqwest::header::HeaderMap;

/// The trade API limits searches and fetches separately. `Stats` (the CDN-cached stat
/// list and static data) and `Leagues` (the league list) have no published limits; they
/// only get blocked after a failure, each on its own, so a failed league list never delays
/// the stat list a rare's price check needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Policy {
    Search,
    Fetch,
    Stats,
    Leagues,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rule {
    pub max: u32,
    pub period: Duration,
}

#[derive(Debug, Clone, Copy)]
struct Observed {
    hits: u32,
    period: Duration,
    at: Instant,
}

#[derive(Debug)]
struct PolicyState {
    rules: Vec<Rule>,
    observed: Vec<Observed>,
    sent: VecDeque<Instant>,
    blocked_until: Option<Instant>,
}

impl PolicyState {
    fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules,
            observed: Vec::new(),
            sent: VecDeque::new(),
            blocked_until: None,
        }
    }

    /// `Err(wait)` when one more request now would break a rule.
    fn check(&self, now: Instant) -> Result<(), Duration> {
        if let Some(until) = self.blocked_until.filter(|u| *u > now) {
            return Err(until - now);
        }
        let mut wait = Duration::ZERO;
        for rule in &self.rules {
            let window_start = now.checked_sub(rule.period);
            let in_window: Vec<Instant> = self
                .sent
                .iter()
                .copied()
                .filter(|t| window_start.is_none_or(|s| *t > s))
                .collect();
            if in_window.len() as u32 >= rule.max {
                // The request that has to leave the window before we may send again.
                let idx = in_window.len() - rule.max as usize;
                wait = wait.max((in_window[idx] + rule.period).saturating_duration_since(now));
            }
            for obs in &self.observed {
                let still_counts = obs.at + obs.period > now;
                // Hits the server reported, plus what we sent since that report.
                let since = self.sent.iter().filter(|t| **t > obs.at).count() as u32;
                if obs.period == rule.period && still_counts && obs.hits + since >= rule.max {
                    wait = wait.max((obs.at + obs.period).saturating_duration_since(now));
                }
            }
        }
        if wait > Duration::ZERO {
            Err(wait)
        } else {
            Ok(())
        }
    }

    fn record(&mut self, now: Instant) {
        self.sent.push_back(now);
        let longest = self
            .rules
            .iter()
            .map(|r| r.period)
            .max()
            .unwrap_or(Duration::ZERO);
        while let Some(first) = self.sent.front() {
            if now.saturating_duration_since(*first) > longest {
                self.sent.pop_front();
            } else {
                break;
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct RateLimiter {
    search: PolicyState,
    fetch: PolicyState,
    stats: PolicyState,
    leagues: PolicyState,
}

impl Default for RateLimiter {
    /// Limits observed on the live API (Nov 2026), used until the first response tells us
    /// the real ones.
    fn default() -> Self {
        let rule = |max, secs| Rule {
            max,
            period: Duration::from_secs(secs),
        };
        Self {
            search: PolicyState::new(vec![rule(5, 10), rule(15, 60), rule(30, 300)]),
            fetch: PolicyState::new(vec![rule(12, 4), rule(16, 12), rule(50, 300)]),
            stats: PolicyState::new(Vec::new()),
            leagues: PolicyState::new(Vec::new()),
        }
    }
}

impl RateLimiter {
    fn state(&mut self, policy: Policy) -> &mut PolicyState {
        match policy {
            Policy::Search => &mut self.search,
            Policy::Fetch => &mut self.fetch,
            Policy::Stats => &mut self.stats,
            Policy::Leagues => &mut self.leagues,
        }
    }

    /// Reserves one request in each policy, all or nothing. `Err(wait)` when any of them
    /// would break a limit; nothing is recorded then.
    pub(crate) fn acquire(&mut self, policies: &[Policy], now: Instant) -> Result<(), Duration> {
        let mut wait = Duration::ZERO;
        for p in policies {
            if let Err(w) = self.state(*p).check(now) {
                wait = wait.max(w);
            }
        }
        if wait > Duration::ZERO {
            return Err(wait);
        }
        for p in policies {
            self.state(*p).record(now);
        }
        Ok(())
    }

    /// How long until one more request in each policy would fit; zero when it fits now.
    /// Records nothing (unlike [`RateLimiter::acquire`]).
    pub(crate) fn wait_for(&self, policies: &[Policy], now: Instant) -> Duration {
        policies
            .iter()
            .map(|p| {
                let state = match p {
                    Policy::Search => &self.search,
                    Policy::Fetch => &self.fetch,
                    Policy::Stats => &self.stats,
                    Policy::Leagues => &self.leagues,
                };
                state.check(now).err().unwrap_or(Duration::ZERO)
            })
            .max()
            .unwrap_or(Duration::ZERO)
    }

    /// Learns limits and current usage from a response.
    pub(crate) fn update(&mut self, policy: Policy, headers: &HeaderMap, now: Instant) {
        let state = self.state(policy);
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());

        let Some(rule_names) = get("x-rate-limit-rules") else {
            return;
        };
        let mut rules = Vec::new();
        let mut observed = Vec::new();
        let mut penalty = Duration::ZERO;
        for name in rule_names.split(',').map(|n| n.trim().to_ascii_lowercase()) {
            if name.is_empty() {
                continue;
            }
            if let Some(limits) = get(&format!("x-rate-limit-{name}")) {
                rules.extend(parse_triples(limits).map(|(max, period, _)| Rule {
                    max,
                    period: Duration::from_secs(period.into()),
                }));
            }
            if let Some(current) = get(&format!("x-rate-limit-{name}-state")) {
                for (hits, period, active) in parse_triples(current) {
                    observed.push(Observed {
                        hits,
                        period: Duration::from_secs(period.into()),
                        at: now,
                    });
                    penalty = penalty.max(Duration::from_secs(active.into()));
                }
            }
        }
        if !rules.is_empty() {
            state.rules = rules;
        }
        state.observed = observed;
        if penalty > Duration::ZERO {
            state.blocked_until = Some(now + penalty);
        }
        if let Some(secs) = get("retry-after").and_then(|v| v.trim().parse::<u64>().ok()) {
            state.blocked_until = Some(now + Duration::from_secs(secs));
        }
    }

    /// Blocks a policy for `at_least` (a 429 without `Retry-After`, or a failed request
    /// that must not be repeated on every key press). Never shortens an existing block.
    pub(crate) fn block(&mut self, policy: Policy, now: Instant, at_least: Duration) {
        let state = self.state(policy);
        let until = now + at_least;
        if state.blocked_until.is_none_or(|u| u < until) {
            state.blocked_until = Some(until);
        }
    }

    /// Time left on the policy's block (from `Retry-After`, an active penalty or
    /// [`RateLimiter::block`]), if any.
    pub(crate) fn blocked_for(&mut self, policy: Policy, now: Instant) -> Option<Duration> {
        self.state(policy)
            .blocked_until
            .filter(|u| *u > now)
            .map(|u| u - now)
    }
}

/// Parses `a:b:c,a:b:c`, skipping malformed parts.
fn parse_triples(s: &str) -> impl Iterator<Item = (u32, u32, u32)> + '_ {
    s.split(',').filter_map(|part| {
        let mut it = part.trim().split(':').map(|n| n.trim().parse::<u32>().ok());
        Some((it.next()??, it.next()??, it.next()??))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderName, HeaderValue};

    fn headers(text: &str) -> HeaderMap {
        let mut map = HeaderMap::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let (k, v) = line.split_once(':').unwrap();
            map.insert(
                HeaderName::from_bytes(k.trim().as_bytes()).unwrap(),
                HeaderValue::from_str(v.trim()).unwrap(),
            );
        }
        map
    }

    fn fixture() -> HeaderMap {
        headers(include_str!(
            "../../tests/fixtures/trade_rate_limit_headers.txt"
        ))
    }

    #[test]
    fn parses_rules_from_real_headers() {
        let mut rl = RateLimiter::default();
        let now = Instant::now();
        rl.update(Policy::Search, &fixture(), now);
        assert_eq!(rl.search.rules.len(), 4);
        assert_eq!(
            rl.search.rules[0],
            Rule {
                max: 5,
                period: Duration::from_secs(10)
            }
        );
        assert_eq!(rl.search.observed.len(), 4);
        assert!(rl.search.blocked_until.is_none());
    }

    #[test]
    fn refuses_locally_before_exceeding_a_rule() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        rl.update(Policy::Search, &fixture(), t0);
        // The server already counted one search; four more fit in 5 per 10 s.
        for i in 1..=4 {
            rl.acquire(&[Policy::Search], t0 + Duration::from_millis(i))
                .unwrap();
        }
        // The next one inside 10 s is refused, and nothing is sent.
        let wait = rl
            .acquire(&[Policy::Search], t0 + Duration::from_secs(1))
            .unwrap_err();
        assert!(wait > Duration::from_secs(8) && wait <= Duration::from_secs(10));
        // Once the window passed, it is allowed again.
        assert!(
            rl.acquire(&[Policy::Search], t0 + Duration::from_secs(11))
                .is_ok()
        );
    }

    #[test]
    fn wait_for_reports_without_recording() {
        let mut limiter = RateLimiter::default();
        let now = Instant::now();
        assert_eq!(
            limiter.wait_for(&[Policy::Search, Policy::Fetch], now),
            Duration::ZERO
        );
        for _ in 0..5 {
            limiter.acquire(&[Policy::Search], now).unwrap();
        }
        let wait = limiter.wait_for(&[Policy::Search, Policy::Fetch], now);
        assert_eq!(wait, Duration::from_secs(10));
        // Asking again changes nothing.
        assert_eq!(limiter.wait_for(&[Policy::Search], now), wait);
        assert_eq!(limiter.wait_for(&[Policy::Fetch], now), Duration::ZERO);
    }

    #[test]
    fn acquire_is_all_or_nothing() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        rl.block(Policy::Fetch, t0, Duration::from_secs(30));
        assert!(rl.acquire(&[Policy::Search, Policy::Fetch], t0).is_err());
        assert!(rl.search.sent.is_empty());
    }

    #[test]
    fn server_state_counts_other_clients() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        let h = headers(
            "x-rate-limit-rules: Ip\nx-rate-limit-ip: 5:10:60\nx-rate-limit-ip-state: 5:10:0",
        );
        rl.update(Policy::Search, &h, t0);
        assert!(rl.acquire(&[Policy::Search], t0).is_err());
        assert!(
            rl.acquire(&[Policy::Search], t0 + Duration::from_secs(10))
                .is_ok()
        );
    }

    #[test]
    fn retry_after_and_active_penalty_block() {
        let t0 = Instant::now();
        let mut rl = RateLimiter::default();
        rl.update(Policy::Search, &headers("x-rate-limit-rules: Ip\nx-rate-limit-ip: 5:10:60\nx-rate-limit-ip-state: 6:10:60\nretry-after: 60"), t0);
        let wait = rl
            .acquire(&[Policy::Search], t0 + Duration::from_secs(1))
            .unwrap_err();
        assert_eq!(wait, Duration::from_secs(59));
        assert!(
            rl.acquire(&[Policy::Search], t0 + Duration::from_secs(61))
                .is_ok()
        );
    }

    #[test]
    fn our_sends_after_a_report_add_to_server_hits() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        let h = headers(
            "x-rate-limit-rules: Ip\nx-rate-limit-ip: 5:10:60\nx-rate-limit-ip-state: 4:10:0",
        );
        rl.update(Policy::Search, &h, t0);
        rl.acquire(&[Policy::Search], t0 + Duration::from_millis(1))
            .unwrap();
        assert!(
            rl.acquire(&[Policy::Search], t0 + Duration::from_millis(2))
                .is_err()
        );
    }

    #[test]
    fn block_does_not_extend_retry_after_and_reports_the_real_wait() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        rl.update(
            Policy::Fetch,
            &headers("x-rate-limit-rules: Ip\nx-rate-limit-ip: 12:4:10\nx-rate-limit-ip-state: 13:4:10\nretry-after: 10"),
            t0,
        );
        assert_eq!(
            rl.blocked_for(Policy::Fetch, t0),
            Some(Duration::from_secs(10))
        );
        rl.block(Policy::Fetch, t0, Duration::from_secs(5));
        assert_eq!(
            rl.blocked_for(Policy::Fetch, t0),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            rl.blocked_for(Policy::Fetch, t0 + Duration::from_secs(11)),
            None
        );
    }

    #[test]
    fn stats_policy_only_blocks_after_failure() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        for i in 0..50 {
            rl.acquire(&[Policy::Stats], t0 + Duration::from_millis(i))
                .unwrap();
        }
        rl.block(Policy::Stats, t0, Duration::from_secs(60));
        assert!(
            rl.acquire(&[Policy::Stats], t0 + Duration::from_secs(1))
                .is_err()
        );
    }

    #[test]
    fn a_league_list_backoff_leaves_the_stat_list_alone() {
        let mut rl = RateLimiter::default();
        let t0 = Instant::now();
        rl.block(Policy::Leagues, t0, Duration::from_secs(60));
        assert!(rl.acquire(&[Policy::Leagues], t0).is_err());
        assert!(rl.acquire(&[Policy::Stats], t0).is_ok());
    }

    #[test]
    fn ignores_malformed_headers() {
        let mut rl = RateLimiter::default();
        let before = rl.search.rules.clone();
        rl.update(
            Policy::Search,
            &headers("x-rate-limit-rules: Ip\nx-rate-limit-ip: nonsense,5:x:1"),
            Instant::now(),
        );
        assert_eq!(rl.search.rules, before);
    }
}
