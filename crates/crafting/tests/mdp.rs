//! The MDP solver on tiny hand-built processes with values worked out by hand.

use crafting::mdp::{Action, Decision, Process, SolveOptions, solve};

/// States: 0 start, 1 halfway, 2 goal, 3 trap.
struct Toy {
    entry: f64,
    /// From the start: chance of the goal (else the trap) with the "gamble" action.
    gamble: Option<f64>,
    restart: bool,
}

impl Process for Toy {
    type State = u8;

    fn start(&self) -> u8 {
        0
    }

    fn entry_cost(&self) -> f64 {
        self.entry
    }

    fn is_goal(&self, s: &u8) -> bool {
        *s == 2
    }

    fn actions(&self, s: &u8) -> Vec<Action<u8>> {
        let a = |id: &str, cost: f64, outcomes: Vec<(u8, f64)>| Action {
            id: id.into(),
            name: id.into(),
            cost,
            outcomes,
        };
        match (s, self.gamble) {
            (0, Some(p)) => vec![a("gamble", 1.0, vec![(2, p), (3, 1.0 - p)])],
            (0, None) => vec![a("step", 1.0, vec![(1, 0.5), (0, 0.5)])],
            (1, _) => vec![
                a("try", 2.0, vec![(2, 0.5), (1, 0.5)]),
                a("sure", 10.0, vec![(2, 1.0)]),
            ],
            (3, _) => vec![a("fix", 100.0, vec![(2, 1.0)])],
            _ => vec![],
        }
    }

    fn restart_cost(&self, _s: &u8) -> Option<f64> {
        self.restart.then_some(0.0)
    }

    fn describe(&self, s: &u8) -> String {
        format!("state {s}")
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

#[test]
fn picks_the_cheaper_action() {
    // V1 = min(2 / 0.5, 10) = 4; V0 = 1 + 0.5·4 + 0.5·V0 ⇒ 6; plus the base 3.
    let toy = Toy {
        entry: 3.0,
        gamble: None,
        restart: true,
    };
    let sol = solve(&toy, &SolveOptions::default(), None).unwrap();
    close(sol.expected_cost.unwrap(), 9.0);
    assert!(sol.converged);
    let at_1 = sol.guide.iter().find(|l| l.state == "state 1").unwrap();
    assert_eq!(
        at_1.decision,
        Decision::Use {
            id: "try".into(),
            name: "try".into()
        }
    );
}

#[test]
fn restarts_instead_of_an_expensive_fix() {
    // Restarting from the trap: V0 = 1 + 0.9·(3 + V0) ⇒ 37 (fixing would cost 100).
    let toy = Toy {
        entry: 3.0,
        gamble: Some(0.1),
        restart: true,
    };
    for warm in [None, Some(1.0), Some(1000.0)] {
        let sol = solve(&toy, &SolveOptions::default(), warm).unwrap();
        close(sol.expected_cost.unwrap(), 40.0);
        let trap = sol.guide.iter().find(|l| l.state == "state 3").unwrap();
        assert_eq!(trap.decision, Decision::Restart);
    }
    // Without restarts: 1 + 0.9·100 = 91, plus the base.
    let toy = Toy {
        entry: 3.0,
        gamble: Some(0.1),
        restart: false,
    };
    let sol = solve(&toy, &SolveOptions::default(), None).unwrap();
    close(sol.expected_cost.unwrap(), 94.0);
}

#[test]
fn budget_and_percentiles_are_deterministic() {
    let toy = Toy {
        entry: 3.0,
        gamble: Some(0.1),
        restart: true,
    };
    let opts = SolveOptions {
        budget: Some(40.0),
        runs: 4_000,
        seed: 1,
        ..SolveOptions::default()
    };
    let a = solve(&toy, &opts, None).unwrap();
    let b = solve(&toy, &opts, None).unwrap();
    assert_eq!(a, b);
    // Each attempt costs 4; within 40 means a hit in the first 10: 1 - 0.9^10 ≈ 0.651.
    let p = a.p_within_budget.unwrap();
    assert!((p - (1.0 - 0.9f64.powi(10))).abs() < 0.03, "{p}");
    assert_eq!(a.finished, a.runs);
    assert!(a.p50_cost.unwrap() <= a.p90_cost.unwrap());
    // The sampled crafts agree with value iteration (within 5%), and the cost is right-skewed.
    let (mean, exact) = (a.sim_mean.unwrap(), a.expected_cost.unwrap());
    assert!((mean - exact).abs() <= 0.05 * exact, "{mean} vs {exact}");
    assert!(a.p50_cost.unwrap() < mean);
}

#[test]
fn unreachable_and_too_large() {
    struct Stuck;
    impl Process for Stuck {
        type State = u8;
        fn start(&self) -> u8 {
            0
        }
        fn entry_cost(&self) -> f64 {
            1.0
        }
        fn is_goal(&self, _: &u8) -> bool {
            false
        }
        fn actions(&self, _: &u8) -> Vec<Action<u8>> {
            Vec::new()
        }
        fn restart_cost(&self, _: &u8) -> Option<f64> {
            None
        }
        fn describe(&self, _: &u8) -> String {
            String::new()
        }
    }
    assert_eq!(
        solve(&Stuck, &SolveOptions::default(), None)
            .unwrap()
            .expected_cost,
        None
    );
    let toy = Toy {
        entry: 3.0,
        gamble: None,
        restart: true,
    };
    let tiny = SolveOptions {
        max_states: 1,
        ..SolveOptions::default()
    };
    assert!(matches!(
        solve(&toy, &tiny, None),
        Err(crafting::Error::TooLarge)
    ));
    // A cancel from another thread stops it like the deadline.
    let cancelled = SolveOptions {
        cancel: Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            true,
        ))),
        ..SolveOptions::default()
    };
    assert!(matches!(
        solve(&toy, &cancelled, None),
        Err(crafting::Error::TooLarge)
    ));
}

/// From the start only a dead end is reachable; restarting is allowed everywhere.
struct DeadEnd {
    free_spin: bool,
}

impl Process for DeadEnd {
    type State = u8;
    fn start(&self) -> u8 {
        0
    }
    fn entry_cost(&self) -> f64 {
        2.0
    }
    fn is_goal(&self, s: &u8) -> bool {
        *s == 9
    }
    fn actions(&self, s: &u8) -> Vec<Action<u8>> {
        let a = |id: &str, cost: f64, outcomes: Vec<(u8, f64)>| Action {
            id: id.into(),
            name: id.into(),
            cost,
            outcomes,
        };
        match s {
            0 => vec![a("go", 1.0, vec![(1, 1.0)])],
            1 if self.free_spin => vec![a("spin", 0.0, vec![(1, 0.5), (2, 0.5)])],
            2 if self.free_spin => vec![a("spin", 0.0, vec![(1, 1.0)])],
            _ => vec![],
        }
    }
    fn restart_cost(&self, s: &u8) -> Option<f64> {
        (*s != 0).then_some(0.0)
    }
    fn describe(&self, s: &u8) -> String {
        format!("state {s}")
    }
}

#[test]
fn unreachable_goal_with_restarts_is_none() {
    for free_spin in [false, true] {
        let sol = solve(&DeadEnd { free_spin }, &SolveOptions::default(), None).unwrap();
        assert_eq!(sol.expected_cost, None, "free_spin {free_spin}");
    }
}

/// A free action loops between two states; the goal costs 5 from either.
struct FreeLoop;

impl Process for FreeLoop {
    type State = u8;
    fn start(&self) -> u8 {
        0
    }
    fn entry_cost(&self) -> f64 {
        0.0
    }
    fn is_goal(&self, s: &u8) -> bool {
        *s == 2
    }
    fn actions(&self, s: &u8) -> Vec<Action<u8>> {
        let a = |id: &str, cost: f64, outcomes: Vec<(u8, f64)>| Action {
            id: id.into(),
            name: id.into(),
            cost,
            outcomes,
        };
        match s {
            0 => vec![
                a("free", 0.0, vec![(1, 1.0)]),
                a("pay", 5.0, vec![(2, 1.0)]),
            ],
            1 => vec![
                a("free", 0.0, vec![(0, 1.0)]),
                a("pay", 5.0, vec![(2, 1.0)]),
            ],
            _ => vec![],
        }
    }
    fn restart_cost(&self, _: &u8) -> Option<f64> {
        None
    }
    fn describe(&self, s: &u8) -> String {
        format!("state {s}")
    }
}

#[test]
fn free_loops_never_look_finished() {
    let sol = solve(&FreeLoop, &SolveOptions::default(), None).unwrap();
    close(sol.expected_cost.unwrap(), 5.0);
    assert_eq!(sol.finished, sol.runs);
}
