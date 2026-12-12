//! Offline tests: the real PoB export `crates/build/tests/fixtures/real_0_5_0.code`, the
//! trade stat list fixture, the poe2scout fixtures and a fake trade source that records
//! every search body and prices it by its minimums.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::Value;

use super::*;
use crate::filters::{RangeFilter, StatFilter, ToggleFilter, TradeRarity};
use crate::trade::query::StatIndex;
use crate::{BoxFuture, Config, ItemSearch, RarePriceSource, scout};

const CODE: &str = include_str!("../../../build/tests/fixtures/real_0_5_0.code");

fn read(file: &str) -> String {
    let path = format!("{}/tests/fixtures/{file}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn snapshot() -> Snapshot {
    let leagues: Vec<scout::League> = serde_json::from_str(&read("scout_leagues.json")).unwrap();
    let league = leagues.into_iter().find(|l| l.is_current).unwrap();
    let page = |f: &str| {
        let p: scout::Page = serde_json::from_str(&read(f)).unwrap();
        p.items
            .into_iter()
            .filter_map(scout::ScoutItem::into_entry)
            .collect()
    };
    Snapshot {
        icons: std::collections::HashMap::new(),
        league: league.value,
        unit: league.base_currency_text.unwrap(),
        divine_price: league.divine_price,
        currency: page("scout_currency.json"),
        uniques: page("build_scout_uniques.json"),
    }
}

/// Fake trade source: real stat matching, fake prices (sum of the enabled minimums).
struct FakeTrade {
    index: StatIndex,
    bodies: std::sync::Mutex<Vec<Value>>,
    /// Answers `ready_in` from the front; zero when empty.
    waits: std::sync::Mutex<VecDeque<Duration>>,
    /// The n-th search (0-based) fails with the error this returns.
    fail: Option<(usize, fn() -> Error)>,
}

impl FakeTrade {
    fn new() -> Self {
        Self {
            index: StatIndex::from_response(
                serde_json::from_str(&read("trade_stats.json")).unwrap(),
            ),
            bodies: std::sync::Mutex::new(Vec::new()),
            waits: std::sync::Mutex::new(VecDeque::new()),
            fail: None,
        }
    }

    fn calls(&self) -> usize {
        self.bodies.lock().unwrap().len()
    }
}

impl RarePriceSource for FakeTrade {
    fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
        Box::pin(async move {
            let RareSearch::Filters(filters) = req.search else {
                panic!("build cost searches with filters");
            };
            let body = query::body(filters)?;
            let n = {
                let mut bodies = self.bodies.lock().unwrap();
                bodies.push(body);
                bodies.len() - 1
            };
            if let Some((at, err)) = self.fail
                && at == n
            {
                return Err(err());
            }
            let value: f64 = filters
                .stats
                .iter()
                .filter(|s| s.enabled)
                .map(|s| s.min.unwrap_or(1.0))
                .sum::<f64>()
                + 1.0;
            Ok(Quote {
                icon: None,
                fetched_at: None,
                ninja_unreachable: false,
                ninja_pair: None,
                samples: Vec::new(),
                source: "trade".into(),
                source_url: Some(format!("https://example.invalid/search/{n}")),
                league: req.league.to_string(),
                value,
                unit: "Exalted Orb".into(),
                low: Some(value),
                high: Some(value),
                volume: Some(u32::from(req.options.listings)),
                skipped_mods: Vec::new(),
                filters: None,
            })
        })
    }

    fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
        Box::pin(async { Ok(()) })
    }

    fn filters<'a>(
        &'a self,
        item: &'a Item,
        options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        Box::pin(async move {
            let search = self.index.filters(item, options)?;
            Ok(ItemSearch {
                filters: search.filters,
                skipped: search.skipped,
            })
        })
    }

    fn ready_in(&self) -> Duration {
        self.waits
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Duration::ZERO)
    }
}

struct Shared(Arc<FakeTrade>);

impl RarePriceSource for Shared {
    fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
        self.0.quote(req)
    }
    fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
        self.0.warm_up()
    }
    fn filters<'a>(
        &'a self,
        item: &'a Item,
        options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        self.0.filters(item, options)
    }
    fn ready_in(&self) -> Duration {
        self.0.ready_in()
    }
}

async fn pricer(fake: Arc<FakeTrade>) -> Pricer {
    let config = Config {
        // The hand-set snapshot's league: a snapshot of another league, or any snapshot
        // with no league decidable, is never served.
        league: Some(snapshot().league),
        // Nothing listens there; the snapshot is set by hand below.
        scout_url: crate::test_server::closed_url(),
        // Never the live poe.ninja (its league list would decide the blank league).
        ninja_url: crate::test_server::closed_url(),
        ..Config::default()
    };
    let pricer = Pricer::with_rare_source(config, Box::new(Shared(fake)));
    *pricer
        .cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((Instant::now(), Arc::new(snapshot())));
    pricer
}

fn slots() -> Vec<BuildSlot> {
    build::decode(CODE)
        .unwrap()
        .equipped_items()
        .into_iter()
        .map(|e| BuildSlot {
            slots: e.slots,
            item: e.item.expect("every real item parses"),
        })
        .collect()
}

const TRADE_ON: BuildCostOptions = BuildCostOptions {
    trade_enabled: true,
};

fn no_progress(_: BuildProgress) {}

fn slot<'a>(cost: &'a BuildCost, name: &str) -> &'a SlotCost {
    cost.slots
        .iter()
        .find(|s| s.slots[0] == name)
        .unwrap_or_else(|| panic!("no slot {name}"))
}

fn price(outcome: &TierOutcome) -> f64 {
    match outcome {
        TierOutcome::Priced { base: Some(b), .. } => *b,
        other => panic!("not priced: {other:?}"),
    }
}

fn stat(id: &str, value: Option<f64>) -> StatFilter {
    StatFilter {
        id: id.into(),
        label: id.into(),
        enabled: true,
        value,
        min: value.map(|v| v - 1.0),
        max: value.map(|v| v + 1.0),
    }
}

fn default_filters() -> TradeFilters {
    TradeFilters {
        stats: vec![
            stat("pseudo.pseudo_total_life", Some(68.0)),
            stat("pseudo.pseudo_total_fire_resistance", Some(31.0)),
            stat("implicit.stat_1", Some(5.0)),
            stat("explicit.stat_2", Some(10.5)),
            stat("explicit.stat_3", None),
            stat("explicit.stat_4", Some(-10.0)),
            stat("rune.stat_5", Some(12.0)),
        ],
        item_level: RangeFilter {
            enabled: true,
            min: Some(80.0),
            max: None,
        },
        quality: RangeFilter {
            enabled: true,
            min: Some(20.0),
            max: None,
        },
        required_level: crate::filters::RangeFilter::default(),
        corrupted: ToggleFilter {
            enabled: true,
            value: true,
        },
        category: Some("accessory.ring".into()),
        rarity: TradeRarity::Nonunique,
        base_type: None,
        name: None,
        groups: Vec::new(),
    }
}

fn mins(f: &TradeFilters) -> Vec<(bool, Option<f64>)> {
    f.stats.iter().map(|s| (s.enabled, s.min)).collect()
}

#[test]
fn tier_rules() {
    let default = default_filters();
    for tier in Tier::ALL {
        let f = tier_filters(&default, tier);
        assert!(
            f.stats.iter().all(|s| s.max.is_none()),
            "{tier:?}: min only"
        );
        assert!(!f.item_level.enabled && !f.quality.enabled && !f.corrupted.enabled);
        assert_eq!(f.category, default.category);
    }
    // Budget: pseudo totals first, then explicits; implicits and runes dropped; at most 3.
    assert_eq!(
        mins(&tier_filters(&default, Tier::Budget)),
        [
            (true, Some(47.0)),
            (true, Some(21.0)),
            (false, Some(3.0)),
            (true, Some(7.35)),
            (false, None),
            (false, None),
            (false, Some(8.0)),
        ]
    );
    // Recommended: everything, 90%, rounded down; no bound without a positive value.
    assert_eq!(
        mins(&tier_filters(&default, Tier::Recommended)),
        [
            (true, Some(61.0)),
            (true, Some(27.0)),
            (true, Some(4.0)),
            (true, Some(9.45)),
            (true, None),
            (true, None),
            (true, Some(10.0)),
        ]
    );
    // Ideal: everything, 110%, rounded up.
    assert_eq!(
        mins(&tier_filters(&default, Tier::Ideal)),
        [
            (true, Some(75.0)),
            (true, Some(35.0)),
            (true, Some(6.0)),
            (true, Some(11.55)),
            (true, None),
            (true, None),
            (true, Some(14.0)),
        ]
    );
}

#[test]
fn budget_of_an_item_with_only_implicits_keeps_one_stat() {
    let mut f = default_filters();
    f.stats = vec![
        stat("implicit.stat_1", Some(5.0)),
        stat("rune.stat_2", Some(3.0)),
    ];
    let budget = tier_filters(&f, Tier::Budget);
    assert_eq!(mins(&budget), [(true, Some(3.0)), (false, Some(2.0))]);
}

#[test]
fn item_class_from_slot_and_base() {
    assert_eq!(item_class("Helmet", "Viper Cap"), Some("Helmets"));
    assert_eq!(item_class("Ring 2", "Gold Ring"), Some("Rings"));
    assert_eq!(
        item_class("Charm 3", "Bright Thawing Charm of the Surgeon"),
        Some("Charms")
    );
    assert_eq!(
        item_class("Flask 1", "Bubbling Ultimate Life Flask of the Bottomless"),
        Some("Life Flasks")
    );
    assert_eq!(
        item_class("Flask 2", "Gargantuan Mana Flask"),
        Some("Mana Flasks")
    );
    assert_eq!(item_class("Weapon 1", "Gemini Crossbow"), Some("Crossbows"));
    assert_eq!(item_class("Weapon 1", "Recurve Bow"), Some("Bows"));
    assert_eq!(
        item_class("Weapon 1", "Ashen Quarterstaff"),
        Some("Quarterstaves")
    );
    assert_eq!(item_class("Weapon 2 Swap", "Tower Shield"), Some("Shields"));
    assert_eq!(item_class("Weapon 1", "Heavy Maul"), Some("Two Hand Maces"));
    assert_eq!(
        item_class("Weapon 1", "Forge Greathammer"),
        Some("Two Hand Maces")
    );
    assert_eq!(
        item_class("Weapon 1", "Studded Greatclub"),
        Some("Two Hand Maces")
    );
    assert_eq!(
        item_class("Weapon 1", "Warpick Hammer"),
        Some("One Hand Maces")
    );
    assert_eq!(
        item_class("Weapon 1", "Wooden Club"),
        Some("One Hand Maces")
    );
    assert_eq!(
        item_class("Weapon 1", "Flanged Mace"),
        Some("One Hand Maces")
    );
    for base in ["Warpick", "Strife Pick", "Morning Star"] {
        assert_eq!(
            item_class("Weapon 1", base),
            Some("One Hand Maces"),
            "{base}"
        );
    }
    assert_eq!(item_class("Weapon 2", "Painted Targe"), Some("Shields"));
    assert_eq!(item_class("Weapon 1", "Heavy Maul of the Bear"), None);
    assert_eq!(item_class("Weapon 1", "Unknown Thing"), None);
    assert_eq!(item_class("Arm 1", "Something"), None);
}

#[tokio::test]
async fn prices_the_real_build_in_three_tiers() {
    let fake = Arc::new(FakeTrade::new());
    let pricer = pricer(fake.clone()).await;
    let seen = std::sync::Mutex::new(Vec::new());
    let progress = |p: BuildProgress| seen.lock().unwrap().push(p);
    let cost = pricer
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &progress)
        .await;

    assert_eq!(cost.stopped, None);
    assert_eq!(cost.league.as_deref(), Some("Conquerors of Wraeclast"));
    assert_eq!(cost.unit.as_deref(), Some("Exalted Orb"));
    assert_eq!(cost.slots.len(), 14);
    assert_eq!(cost.searches, fake.calls());
    // 7 trade items; the flask's and the magic charm's mods are not in the stat list
    // fixture, so 5 are searched, up to 3 tiers each.
    assert!(
        cost.searches > 5 && cost.searches <= 15,
        "{}",
        cost.searches
    );
    for name in ["Flask 1", "Charm 3"] {
        assert!(matches!(
            &slot(&cost, name).tiers.recommended,
            TierOutcome::Failed { reason, .. } if reason.contains("match")
        ));
    }
    let searching = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|p| matches!(p, BuildProgress::Searching { .. }))
        .count();
    assert_eq!(searching, cost.searches);

    // Every searched slot is priced in every tier, budget ≤ recommended ≤ ideal.
    let searched = ["Weapon 1", "Gloves", "Boots", "Amulet", "Ring 1"];
    for s in cost
        .slots
        .iter()
        .filter(|s| searched.contains(&s.slots[0].as_str()))
    {
        let (b, r, i) = (
            price(&s.tiers.budget),
            price(&s.tiers.recommended),
            price(&s.tiers.ideal),
        );
        assert!(b <= r && r <= i, "{}: {b} {r} {i}", s.name);
    }

    // Uniques: poe2scout, one price for all tiers; Headhunter is shown in divines.
    let belt = slot(&cost, "Belt");
    assert_eq!(belt.source, PriceSource::Poe2scout);
    match &belt.tiers.recommended {
        TierOutcome::Priced { unit, base, .. } => {
            assert_eq!(unit, "Divine Orb");
            assert!((base.unwrap() - 30000.0).abs() < 1e-6);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(belt.tiers.budget, belt.tiers.ideal);
    // Rite of Passage is not in the poe2scout fixture.
    let charm = slot(&cost, "Charm 1");
    assert!(matches!(
        charm.tiers.recommended,
        TierOutcome::Failed { .. }
    ));

    // Totals add every priced slot; the unpriced unique, flask and charm are missing.
    for tier in Tier::ALL {
        let total = cost.totals.get(tier);
        assert_eq!(total.missing, 3, "{tier:?}");
        let sum: f64 = cost
            .slots
            .iter()
            .filter_map(|s| match s.tiers.get(tier) {
                TierOutcome::Priced { base, .. } => *base,
                _ => None,
            })
            .sum();
        assert!((total.value - sum).abs() < 1e-6);
    }
    assert!(cost.totals.budget.value <= cost.totals.recommended.value);
    assert!(cost.totals.recommended.value <= cost.totals.ideal.value);

    // The searches: categories from the slots, the weapon by base type, no upper bounds.
    let bodies = fake.bodies.lock().unwrap();
    let categories: Vec<&str> = bodies
        .iter()
        .filter_map(|b| {
            b["query"]["filters"]["type_filters"]["filters"]["category"]["option"].as_str()
        })
        .collect();
    for c in [
        "accessory.amulet",
        "armour.gloves",
        "armour.boots",
        "accessory.ring",
        "weapon.crossbow",
    ] {
        assert!(categories.contains(&c), "{c} in {categories:?}");
    }
    assert!(
        bodies
            .iter()
            .any(|b| b["query"]["type"] == "Gemini Crossbow")
    );
    for b in bodies.iter() {
        for f in b["query"]["stats"][0]["filters"].as_array().unwrap() {
            assert!(f["value"].get("max").is_none(), "{f}");
        }
    }
}

#[tokio::test]
async fn pricing_again_uses_the_cache() {
    let fake = Arc::new(FakeTrade::new());
    let pricer = pricer(fake.clone()).await;
    let cancel = AtomicBool::new(false);
    let first = pricer
        .price_build(&slots(), TRADE_ON, &cancel, &no_progress)
        .await;
    let calls = fake.calls();
    let second = pricer
        .price_build(&slots(), TRADE_ON, &cancel, &no_progress)
        .await;
    assert_eq!(fake.calls(), calls, "no new searches");
    assert_eq!(second.searches, 0);
    assert_eq!(second.totals, first.totals);
}

#[tokio::test]
async fn trade_off_prices_uniques_only() {
    let fake = Arc::new(FakeTrade::new());
    let pricer = pricer(fake.clone()).await;
    let cost = pricer
        .price_build(
            &slots(),
            BuildCostOptions {
                trade_enabled: false,
            },
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert_eq!(fake.calls(), 0);
    assert_eq!(cost.searches, 0);
    assert!(!cost.trade_enabled);
    let rare = slot(&cost, "Ring 1");
    assert_eq!(rare.tiers.recommended, TierOutcome::TradeDisabled);
    assert!(matches!(
        slot(&cost, "Ring 2").tiers.recommended,
        TierOutcome::Priced { .. }
    ));
    assert_eq!(cost.totals.recommended.missing, 8);
}

#[tokio::test]
async fn cancel_stops_before_the_next_search() {
    let fake = Arc::new(FakeTrade::new());
    let pricer = pricer(fake.clone()).await;
    let cancel = AtomicBool::new(false);
    let progress = |p: BuildProgress| {
        if matches!(p, BuildProgress::Searching { .. }) {
            cancel.store(true, Ordering::SeqCst);
        }
    };
    let cost = pricer
        .price_build(&slots(), TRADE_ON, &cancel, &progress)
        .await;
    assert_eq!(cost.stopped.as_deref(), Some("cancelled"));
    assert_eq!(
        fake.calls(),
        1,
        "the search in flight finishes, no other starts"
    );
    let pending = cost
        .slots
        .iter()
        .filter(|s| s.tiers.ideal == TierOutcome::Pending)
        .count();
    assert!(pending >= 5, "{pending}");

    // Resuming reuses the finished search.
    cancel.store(false, Ordering::SeqCst);
    let resumed = pricer
        .price_build(&slots(), TRADE_ON, &cancel, &no_progress)
        .await;
    assert_eq!(resumed.stopped, None);
    assert_eq!(resumed.searches + 1, fake.calls());
}

#[tokio::test]
async fn a_rate_limit_refusal_stops_the_run() {
    let mut fake = FakeTrade::new();
    fake.fail = Some((1, || Error::RateLimited { wait_secs: 60 }));
    let fake = Arc::new(fake);
    let pricer = pricer(fake.clone()).await;
    let cost = pricer
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert_eq!(
        fake.calls(),
        2,
        "never retried, nothing sent after the refusal"
    );
    assert!(cost.stopped.unwrap().contains("rate limit"));
    let priced = cost
        .slots
        .iter()
        .filter(|s| s.source == PriceSource::Trade)
        .flat_map(|s| Tier::ALL.map(|t| s.tiers.get(t).clone()))
        .filter(|o| matches!(o, TierOutcome::Priced { .. }))
        .count();
    assert!(priced >= 1);
}

#[tokio::test]
async fn no_listings_fails_one_tier_and_goes_on() {
    let mut fake = FakeTrade::new();
    fake.fail = Some((0, || Error::NoListings));
    let fake = Arc::new(fake);
    let pricer = pricer(fake.clone()).await;
    let cost = pricer
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert_eq!(cost.stopped, None);
    assert_eq!(cost.searches, fake.calls());
    let failed = cost
        .slots
        .iter()
        .flat_map(|s| Tier::ALL.map(|t| s.tiers.get(t).clone()))
        .filter(|o| matches!(o, TierOutcome::Failed { .. }))
        .count();
    // The unpriced unique (3 tiers) plus at least the failed search.
    assert!(failed >= 4, "{failed}");
}

#[tokio::test]
async fn waits_for_the_rate_limiter_and_reports_it() {
    let fake = Arc::new(FakeTrade::new());
    fake.waits
        .lock()
        .unwrap()
        .extend([Duration::from_millis(20), Duration::from_millis(10)]);
    let pricer = pricer(fake.clone()).await;
    let seen = std::sync::Mutex::new(Vec::new());
    let progress = |p: BuildProgress| seen.lock().unwrap().push(p);
    let cost = pricer
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &progress)
        .await;
    assert_eq!(cost.stopped, None);
    let seen = seen.lock().unwrap();
    assert!(matches!(
        seen[0],
        BuildProgress::Waiting {
            wait_secs: 1,
            done: 0,
            ..
        }
    ));
    assert!(matches!(seen[1], BuildProgress::Waiting { .. }));
    assert!(matches!(seen[2], BuildProgress::Searching { done: 0, .. }));
}

#[tokio::test]
async fn a_long_penalty_stops_without_searching() {
    let fake = Arc::new(FakeTrade::new());
    fake.waits
        .lock()
        .unwrap()
        .push_back(MAX_WAIT + Duration::from_secs(1));
    let pricer = pricer(fake.clone()).await;
    let cost = pricer
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert_eq!(fake.calls(), 0);
    assert!(cost.stopped.unwrap().contains("301s"));
}

#[test]
fn build_cost_json_shape() {
    let outcome = TierOutcome::Priced {
        value: 2.0,
        unit: "Divine Orb".into(),
        base: Some(760.0),
        listings: Some(10),
        url: None,
        at: Some(1),
        low: None,
    };
    let json = serde_json::to_value(&outcome).unwrap();
    assert_eq!(json["status"], "priced");
    assert_eq!(json["base"], 760.0);
    assert_eq!(
        serde_json::to_value(TierOutcome::Pending).unwrap()["status"],
        "pending"
    );
    assert_eq!(
        serde_json::to_value(TierOutcome::TradeDisabled).unwrap()["status"],
        "trade_disabled"
    );
    let progress = BuildProgress::Waiting {
        wait_secs: 3,
        done: 1,
        total: 9,
    };
    assert_eq!(serde_json::to_value(&progress).unwrap()["kind"], "waiting");
    assert_eq!(
        serde_json::to_value(Tier::Recommended).unwrap(),
        "recommended"
    );
}

#[tokio::test]
async fn a_magic_weapon_of_unknown_class_is_not_searched() {
    let fake = Arc::new(FakeTrade::new());
    let pricer = pricer(fake.clone()).await;
    let item = item_parser::parse(
        "Rarity: Magic\nHeavy Maul of the Bear\n--------\nItem Level: 80\n--------\n+12 to Strength",
    )
    .unwrap();
    assert_eq!(item.item_class, None);
    let slots = [BuildSlot {
        slots: vec!["Weapon 1".into()],
        item,
    }];
    let cost = pricer
        .price_build(&slots, TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert_eq!(fake.calls(), 0);
    assert_eq!(cost.stopped, None);
    assert!(matches!(
        &cost.slots[0].tiers.recommended,
        TierOutcome::Failed { reason, .. } if reason.contains("not priced")
    ));
}

#[tokio::test]
async fn price_missing_only_resumes_a_stopped_run_after_a_restart() {
    // First run stops on a rate limit at the third search.
    let mut first_fake = FakeTrade::new();
    first_fake.fail = Some((2, || Error::RateLimited { wait_secs: 60 }));
    let first_fake = Arc::new(first_fake);
    let first = pricer(first_fake.clone())
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert!(first.stopped.is_some());
    assert!(first.has_missing(true));
    let done_before: usize = first
        .slots
        .iter()
        .filter(|s| s.source == PriceSource::Trade)
        .flat_map(|s| Tier::ALL.map(|t| s.tiers.get(t).clone()))
        .filter(|o| matches!(o, TierOutcome::Priced { at: Some(_), .. }))
        .count();
    assert!(done_before >= 2);
    // Priced or failed for good: kept as they are.
    let kept: usize = first
        .slots
        .iter()
        .filter(|s| s.source == PriceSource::Trade)
        .flat_map(|s| Tier::ALL.map(|t| s.tiers.get(t).clone()))
        .filter(|o| matches!(o, TierOutcome::Priced { .. } | TierOutcome::Failed { .. }))
        .count();

    // As saved on disk and read back by a new app (empty in-memory cache).
    let saved = serde_json::to_string(&first).unwrap();
    let previous: BuildCost = serde_json::from_str(&saved).unwrap();
    assert_eq!(previous, first);

    let fake = Arc::new(FakeTrade::new());
    let fresh = pricer(fake.clone()).await;
    let resumed = fresh
        .price_build_resuming(
            &slots(),
            TRADE_ON,
            Some(&previous),
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert_eq!(resumed.stopped, None);
    assert!(!resumed.has_missing(true));
    assert_eq!(resumed.reused, kept);
    // The two finished searches are not sent again; the full run needs them all.
    let all = pricer(Arc::new(FakeTrade::new()))
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert_eq!(resumed.searches, fake.calls());
    assert_eq!(resumed.searches + 2, all.searches);
    assert_eq!(resumed.totals, all.totals, "same prices, fewer searches");
}

#[tokio::test]
async fn re_price_all_ignores_the_last_result() {
    let previous = pricer(Arc::new(FakeTrade::new()))
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    let fake = Arc::new(FakeTrade::new());
    let all = pricer(fake.clone())
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    assert_eq!(all.reused, 0);
    assert_eq!(all.searches, previous.searches);

    // A complete last result: "missing only" searches nothing.
    let fake = Arc::new(FakeTrade::new());
    let none = pricer(fake.clone())
        .await
        .price_build_resuming(
            &slots(),
            TRADE_ON,
            Some(&previous),
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert_eq!(fake.calls(), 0);
    assert_eq!(none.totals, previous.totals);
}

#[tokio::test]
async fn a_last_result_of_another_league_is_not_reused() {
    let mut previous = pricer(Arc::new(FakeTrade::new()))
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    previous.league = Some("Another League".into());
    let fake = Arc::new(FakeTrade::new());
    let cost = pricer(fake.clone())
        .await
        .price_build_resuming(
            &slots(),
            TRADE_ON,
            Some(&previous),
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert_eq!(cost.reused, 0);
    assert_eq!(cost.searches, previous.searches);
}

#[tokio::test]
async fn tiers_skipped_with_trade_off_are_missing_once_trade_is_on() {
    let off = pricer(Arc::new(FakeTrade::new()))
        .await
        .price_build(
            &slots(),
            BuildCostOptions {
                trade_enabled: false,
            },
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert!(!off.has_missing(false));
    assert!(off.has_missing(true));
    let fake = Arc::new(FakeTrade::new());
    let on = pricer(fake.clone())
        .await
        .price_build_resuming(
            &slots(),
            TRADE_ON,
            Some(&off),
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert!(fake.calls() > 0);
    assert!(!on.has_missing(true));
}

#[test]
fn progression_fraction_follows_the_level() {
    assert_eq!(progression_fraction(1, 90), PROGRESSION_MIN_FRACTION);
    assert!((progression_fraction(45, 90) - 0.5).abs() < 1e-9);
    assert_eq!(progression_fraction(90, 90), BUDGET_MIN);
    assert_eq!(progression_fraction(100, 90), BUDGET_MIN);
    assert_eq!(progression_fraction(10, 0), BUDGET_MIN);
}

#[test]
fn progression_filters_scale_the_budget_stats_and_cap_the_level() {
    let default = default_filters();
    let f = progression_filters(&default, 30, 0.4, &[]);
    let budget = tier_filters(&default, Tier::Budget);
    // Same stats as the budget tier, lower minimums.
    let enabled = |f: &TradeFilters| {
        f.stats
            .iter()
            .filter(|s| s.enabled)
            .map(|s| s.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(enabled(&f), enabled(&budget));
    assert_eq!(f.stats[0].min, Some(27.0)); // 68 life × 0.4, rounded down
    assert_eq!(f.stats[1].min, Some(12.0)); // 31% fire × 0.4
    assert!(f.stats.iter().all(|s| s.max.is_none()));
    assert!(!f.item_level.enabled && !f.quality.enabled && !f.corrupted.enabled);
    assert_eq!(
        f.required_level,
        RangeFilter {
            enabled: true,
            min: None,
            max: Some(30.0)
        }
    );
    assert_eq!(f.rarity, TradeRarity::Nonunique);
    assert_eq!(f.base_type, None);

    let body = query::body(&f).unwrap();
    assert_eq!(
        body["query"]["filters"]["req_filters"]["filters"]["lvl"],
        serde_json::json!({ "max": 30.0 })
    );
    // Off by default: no requirement filter in other searches.
    let body = query::body(&budget).unwrap();
    assert!(body["query"]["filters"].get("req_filters").is_none());
}

#[tokio::test]
async fn progression_prices_a_slot_with_one_search() {
    let fake = Arc::new(FakeTrade::new());
    let pricer = pricer(fake.clone()).await;
    let ring = slots()
        .into_iter()
        .find(|s| s.slots[0] == "Ring 1")
        .unwrap();
    let quote = pricer
        .price_progression("Ring 1", &ring.item, 20, 0.3, &[], RareOptions::default())
        .await
        .unwrap();
    // With the guide's selection: exactly those stats, in that order, with those minimums.
    let wanted: Vec<ProgressionStat> = vec![
        ("+#% total to Lightning Resistance".into(), Some(11.0)),
        ("+#% total to Cold Resistance".into(), Some(5.0)),
        // Not matched by the stat list fixture: left out, never replaced by another stat.
        ("#% increased Lightning Damage".into(), Some(8.0)),
    ];
    pricer
        .price_progression(
            "Ring 1",
            &ring.item,
            20,
            0.3,
            &wanted,
            RareOptions::default(),
        )
        .await
        .unwrap();
    let body = fake.bodies.lock().unwrap()[1].clone();
    assert_eq!(
        body["query"]["stats"][0]["filters"],
        serde_json::json!([
            { "id": "pseudo.pseudo_total_lightning_resistance", "value": { "min": 11.0 } },
            { "id": "pseudo.pseudo_total_cold_resistance", "value": { "min": 5.0 } },
        ]),
        "{body}"
    );
    assert!(quote.value > 0.0);
    let body = fake.bodies.lock().unwrap()[0].clone();
    assert_eq!(
        body["query"]["filters"]["req_filters"]["filters"]["lvl"]["max"],
        20.0
    );
    assert!(body["query"].get("type").is_none(), "any base: {body}");
}

#[test]
fn filters_without_required_level_still_deserialize() {
    let mut value = serde_json::to_value(default_filters()).unwrap();
    value.as_object_mut().unwrap().remove("required_level");
    let back: TradeFilters = serde_json::from_value(value).unwrap();
    assert!(!back.required_level.enabled);
}

#[tokio::test]
async fn price_missing_only_retries_transient_failures_and_keeps_definitive_ones() {
    let mut previous = pricer(Arc::new(FakeTrade::new()))
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    let full = previous.searches;
    let trade_slots: Vec<usize> = previous
        .slots
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.source == PriceSource::Trade && matches!(s.tiers.budget, TierOutcome::Priced { .. })
        })
        .map(|(i, _)| i)
        .collect();
    let (retry, keep) = (trade_slots[0], trade_slots[1]);
    previous.slots[retry].tiers = PerTier::from_fn(|_| TierOutcome::Failed {
        reason: "poe2scout is unavailable".into(),
        transient: true,
    });
    previous.slots[keep].tiers = PerTier::from_fn(|_| TierOutcome::Failed {
        reason: "no listings".into(),
        transient: false,
    });
    assert!(previous.has_missing(true));

    let fake = Arc::new(FakeTrade::new());
    let resumed = pricer(fake.clone())
        .await
        .price_build_resuming(
            &slots(),
            TRADE_ON,
            Some(&previous),
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert!(fake.calls() >= 1 && fake.calls() < full, "{}", fake.calls());
    assert!(matches!(
        resumed.slots[retry].tiers.budget,
        TierOutcome::Priced { .. }
    ));
    assert!(matches!(
        &resumed.slots[keep].tiers.budget,
        TierOutcome::Failed {
            transient: false,
            ..
        }
    ));
}

#[tokio::test]
async fn a_league_spelled_differently_is_the_same_league() {
    let mut previous = pricer(Arc::new(FakeTrade::new()))
        .await
        .price_build(&slots(), TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    previous.league = previous.league.map(|l| l.to_uppercase());
    let fake = Arc::new(FakeTrade::new());
    pricer(fake.clone())
        .await
        .price_build_resuming(
            &slots(),
            TRADE_ON,
            Some(&previous),
            &AtomicBool::new(false),
            &no_progress,
        )
        .await;
    assert_eq!(fake.calls(), 0);
}

#[test]
fn progression_searches_exactly_the_wanted_stats_in_order() {
    let mut default = default_filters();
    default.stats[0].label = "+# total maximum Life".into();
    default.stats[1].label = "+#% total to Fire Resistance".into();
    let wanted: Vec<ProgressionStat> = vec![
        ("+#% total to Fire Resistance".into(), Some(12.0)),
        ("+# total maximum Life".into(), Some(27.0)),
        ("#% increased Nothing".into(), Some(1.0)), // no such filter: left out
    ];
    let f = progression_filters(&default, 30, 0.4, &wanted);
    let enabled: Vec<(&str, Option<f64>)> = f
        .stats
        .iter()
        .filter(|s| s.enabled)
        .map(|s| (s.id.as_str(), s.min))
        .collect();
    assert_eq!(
        enabled,
        [
            ("pseudo.pseudo_total_fire_resistance", Some(12.0)),
            ("pseudo.pseudo_total_life", Some(27.0)),
        ]
    );
    // The rest stay in the filters, off.
    assert_eq!(f.stats.len(), default.stats.len());
    // Nothing matches: the budget tier's stats, never a search without stats.
    let none: Vec<ProgressionStat> = vec![("#% increased Nothing".into(), Some(1.0))];
    let f = progression_filters(&default, 30, 0.4, &none);
    let budget = progression_filters(&default, 30, 0.4, &[]);
    assert_eq!(f, budget);
    assert!(f.stats.iter().any(|s| s.enabled));
    assert_eq!(
        stat_key("+20% increased Rarity of Items found"),
        stat_key("#% increased Rarity of Items found")
    );
    assert_eq!(
        stat_key("Adds 3 to 7.5 Fire Damage"),
        "adds # to # fire damage"
    );
}

#[test]
fn stop_reasons_carry_a_code() {
    let (english, text) = stop_by(&Error::RateLimited { wait_secs: 5 });
    assert_eq!(english, Error::RateLimited { wait_secs: 5 }.to_string());
    assert_eq!(text.code, "error.rate_limited");
    assert_eq!(text.params["wait"], "5");
    assert_eq!(cancelled().1.code, "cost_cancelled");
}

// --- test17: Budget looked dearer than Recommended and Ideal --------------------------
//
// The saved result of that run (`build_price_test17.json`, trade search links removed):
// Budget 22 191 ex (Weapon 1 142 ex, Gloves 22.5 div, Boots 1 ex plus the uniques),
// Recommended and Ideal 12 889 ex (the uniques only: their Weapon 1 and Gloves searches
// found no listings, Boots and the rest stayed pending when the rate limit stopped the
// run). Each tier summed only the slots it had a price for.

fn test17() -> BuildCost {
    let (saved, note) = saved::SavedBuildPrices::from_json(&read("build_price_test17.json"));
    assert_eq!(note, None);
    saved.entries[0].cost.clone()
}

#[test]
fn test17_own_sums_are_not_comparable() {
    let cost = test17();
    // The bug as seen: each tier's own sum has Budget above the others...
    assert!(cost.totals.budget.value > cost.totals.recommended.value);
    assert_eq!(cost.totals.recommended.value, cost.totals.ideal.value);
    assert_eq!(cost.totals.budget.missing, 4);
    assert_eq!(cost.totals.recommended.missing, 7);
    // ...because they sum different slots: Weapon 1, Gloves and Boots only in Budget.
    for name in ["Weapon 1", "Gloves", "Boots"] {
        let s = slot(&cost, name);
        assert!(s.price.budget.is_some(), "{name}");
        assert!(s.price.recommended.is_none(), "{name}");
        assert!(s.price.ideal.is_none(), "{name}");
    }
}

#[test]
fn test17_tiers_are_never_collapsed_to_the_common_slots() {
    let cost = test17();
    // Only the 7 uniques have a price in every tier, but no total is cut down to them:
    // each tier shows its own sum with its own missing slots (pricing-sanity).
    assert_eq!(cost.compared_slots, 7);
    let t = &cost.totals;
    assert!((t.recommended.value - 12_889.497_703_610_87).abs() < 1e-6);
    assert!(t.budget.value > t.recommended.value);
    assert!(t.recommended.missing > t.budget.missing);
}

#[test]
fn test17_mixed_runs_are_marked() {
    let cost = test17();
    // 7 tiers kept from the run before (Weapon 1, Gloves, Boots's budget), uniques priced
    // again ~6 minutes later.
    assert_eq!(cost.reused, 7);
    assert!(cost.mixed_runs);
    let oldest = cost.oldest_price_at().unwrap();
    let newest = cost.newest_price_at.unwrap();
    assert_eq!(newest - oldest, 1_796_143_506 - 1_796_143_164);
}

/// One slot with the given base prices per tier (None: no listings).
fn tiered(budget: Option<f64>, recommended: Option<f64>, ideal: Option<f64>) -> SlotCost {
    let outcome = |v: Option<f64>| match v {
        Some(v) => TierOutcome::Priced {
            value: v,
            unit: "Exalted Orb".into(),
            base: Some(v),
            listings: Some(3),
            url: None,
            at: Some(1_000),
            low: None,
        },
        None => TierOutcome::Failed {
            reason: "no listings".into(),
            transient: false,
        },
    };
    SlotCost {
        slots: vec!["Gloves".into()],
        name: "Blood Talons".into(),
        rarity: Rarity::Rare,
        source: PriceSource::Trade,
        tiers: PerTier {
            budget: outcome(budget),
            recommended: outcome(recommended),
            ideal: outcome(ideal),
        },
        skipped_mods: Vec::new(),
        price: PerTier::default(),
        level: None,
        doubt: PerTier::default(),
    }
}

fn settled(slots: Vec<SlotCost>, reused: usize) -> BuildCost {
    let mut cost = test17();
    cost.slots = slots;
    cost.reused = reused;
    cost.settle();
    cost
}

#[test]
fn tiers_are_never_lowered_to_another_tier() {
    // test17's gloves (medians saved before the robust price): Budget 22.5 div over 10
    // listings, Recommended 9 div over 3. Each tier shows its own search's price; nothing
    // is lowered to another tier, so the tiers can't collapse into one number.
    let cost = settled(vec![tiered(Some(9_159.0), Some(3_663.0), Some(5_000.0))], 0);
    let s = &cost.slots[0];
    assert_eq!(s.price.budget, Some(9_159.0));
    assert_eq!(s.price.recommended, Some(3_663.0));
    assert_eq!(s.price.ideal, Some(5_000.0));
    assert_eq!(s.doubt, PerTier::default());
    assert_eq!(cost.totals.budget.value, 9_159.0);

    // A robust price (with its cheapest listing kept) of a stricter tier below a looser
    // one's: the stricter one's sample is price fixers, so it is doubtful, not summed.
    let mut robust = tiered(Some(4_000.0), Some(1_000.0), Some(6_000.0));
    for tier in Tier::ALL {
        if let TierOutcome::Priced { low, base, .. } = robust.tiers.get_mut(tier) {
            *low = *base;
        }
    }
    let cost = settled(vec![robust], 0);
    let s = &cost.slots[0];
    assert_eq!(s.price.budget, Some(4_000.0));
    assert_eq!(s.price.recommended, None);
    assert_eq!(s.doubt.recommended, Some(Doubt::BelowLooser));
    assert_eq!(s.price.ideal, Some(6_000.0));
    assert_eq!(
        (
            cost.totals.recommended.missing,
            cost.totals.recommended.doubtful
        ),
        (1, 1)
    );
    // In order already: nothing changes.
    let cost = settled(vec![tiered(Some(1.0), Some(2.0), Some(3.0))], 0);
    assert_eq!(cost.slots[0].doubt, PerTier::default());
    assert_eq!(cost.slots[0].price.budget, Some(1.0));

    // A pre-change saved Budget (a median, no `low`) is no floor: "Price missing only"
    // prices Recommended now at the 3rd cheapest, below that old median, and it counts.
    let mut resumed = tiered(Some(4_000.0), Some(1_000.0), None);
    if let TierOutcome::Priced { low, base, at, .. } = &mut resumed.tiers.recommended {
        *low = *base;
        *at = Some(1_000 + 5 * CACHE_TTL.as_secs());
    }
    let cost = settled(vec![resumed], 1);
    assert_eq!(cost.slots[0].price.recommended, Some(1_000.0));
    assert_eq!(cost.slots[0].doubt.recommended, None);

    // Two robust prices from runs further apart than the cache window (the market moved):
    // no floor either.
    let mut moved = tiered(Some(4_000.0), Some(1_000.0), None);
    for tier in [Tier::Budget, Tier::Recommended] {
        if let TierOutcome::Priced { low, base, .. } = moved.tiers.get_mut(tier) {
            *low = *base;
        }
    }
    if let TierOutcome::Priced { at, .. } = &mut moved.tiers.recommended {
        *at = Some(1_000 + CACHE_TTL.as_secs());
    }
    let cost = settled(vec![moved.clone()], 1);
    assert_eq!(cost.slots[0].price.recommended, Some(1_000.0));
    assert_eq!(cost.slots[0].doubt.recommended, None);
    // The same two prices within one window: the stricter one is doubtful.
    if let TierOutcome::Priced { at, .. } = &mut moved.tiers.recommended {
        *at = Some(1_000 + CACHE_TTL.as_secs() - 1);
    }
    let cost = settled(vec![moved], 0);
    assert_eq!(cost.slots[0].doubt.recommended, Some(Doubt::BelowLooser));
}

#[test]
fn doubtful_prices_are_marked_and_left_out() {
    // test20: Boots at 900 div in Recommended from one listing, a level-15 build.
    let mut boots = tiered(Some(380.0), Some(900.0 * 380.0), None);
    boots.level = Some(15);
    if let TierOutcome::Priced { listings, .. } = &mut boots.tiers.recommended {
        *listings = Some(1);
    }
    let mut amulet = tiered(Some(10.0), Some(249.0 * 380.0), Some(300.0 * 380.0));
    amulet.level = Some(15);
    let mut cost = settled(vec![boots, amulet], 0);
    cost.divine_price = Some(380.0);
    cost.settle();
    let (boots, amulet) = (&cost.slots[0], &cost.slots[1]);
    assert_eq!(boots.doubt.recommended, Some(Doubt::FewListings));
    assert_eq!(boots.price.recommended, None);
    // 249 div for a level-15 amulet with 3 listings: above the level's bound.
    assert_eq!(amulet.doubt.recommended, Some(Doubt::AboveLevel));
    assert_eq!(amulet.doubt.budget, None);
    assert_eq!(cost.totals.recommended.value, 0.0);
    assert_eq!(cost.totals.recommended.doubtful, 2);
    // With a strong signal (8 listings or more) the same price counts.
    if let TierOutcome::Priced { listings, .. } = &mut cost.slots[1].tiers.recommended {
        *listings = Some(STRONG_LISTINGS);
    }
    cost.settle();
    assert_eq!(cost.slots[1].price.recommended, Some(249.0 * 380.0));
}

#[test]
fn each_tier_sums_its_own_trusted_prices() {
    let cost = settled(
        vec![
            tiered(Some(9_159.0), None, None),
            tiered(Some(10.0), Some(20.0), Some(30.0)),
            tiered(Some(50.0), Some(40.0), None),
            tiered(Some(5.0), Some(4.0), Some(6.0)),
        ],
        0,
    );
    assert_eq!(cost.compared_slots, 2);
    let t = &cost.totals;
    assert_eq!(
        (t.budget.value, t.recommended.value, t.ideal.value),
        (9_159.0 + 10.0 + 50.0 + 5.0, 64.0, 36.0)
    );
    // Budget has every slot, ideal two: each tier says how many it misses.
    assert_eq!(
        (t.budget.missing, t.recommended.missing, t.ideal.missing),
        (0, 1, 2)
    );
    assert_eq!((t.budget.doubtful, t.ideal.doubtful), (0, 0));
}

#[test]
fn prices_far_apart_are_mixed_runs() {
    let mut late = tiered(Some(1.0), Some(2.0), Some(3.0));
    if let TierOutcome::Priced { at, .. } = &mut late.tiers.ideal {
        *at = Some(1_000 + CACHE_TTL.as_secs());
    }
    assert!(settled(vec![late], 0).mixed_runs);
    // One run, minutes apart and nothing kept: not mixed.
    let cost = settled(vec![tiered(Some(1.0), Some(2.0), Some(3.0))], 0);
    assert!(!cost.mixed_runs);
    // Kept from an earlier run: mixed, however close.
    assert!(settled(vec![tiered(Some(1.0), Some(2.0), Some(3.0))], 1).mixed_runs);
}

#[test]
fn test17_gear_searches_nest_from_budget_to_ideal() {
    // The searches behind those prices: no bug made Budget's gloves dear. Budget keeps
    // the gloves' main mods (life, dexterity and the +2 to Level of all Projectile
    // Skills, at least +1), and gloves with a projectile skill level (a Marksman
    // modifier) are rare on trade. Every tier asks for at least what the tier below asks,
    // so its listings are a subset of the lower tier's.
    let xml = read("pob_test17_gear.xml");
    let build = build::parse_xml(&xml).unwrap();
    let fake = FakeTrade::new();
    let mut seen = 0;
    for e in build.equipped_items() {
        let mut item = e.item.expect("parses");
        item.item_class = item_class(&e.slots[0], &item.base_type).map(str::to_string);
        let search = fake.index.filters(&item, RareOptions::default()).unwrap();
        let tiers = PerTier::from_fn(|t| tier_filters(&search.filters, t));
        let on = |f: &TradeFilters| -> Vec<(String, Option<f64>)> {
            f.stats
                .iter()
                .filter(|s| s.enabled)
                .map(|s| (s.id.clone(), s.min))
                .collect()
        };
        for (lower, upper) in [
            (&tiers.budget, &tiers.recommended),
            (&tiers.recommended, &tiers.ideal),
        ] {
            assert_eq!(lower.category, upper.category);
            assert_eq!(lower.rarity, upper.rarity);
            for (id, min) in on(lower) {
                let up = on(upper).into_iter().find(|(u, _)| *u == id);
                let (_, up_min) = up.unwrap_or_else(|| panic!("{id} dropped above"));
                assert!(min.unwrap_or(0.0) <= up_min.unwrap_or(0.0), "{id}");
            }
        }
        if e.slots[0] == "Gloves" {
            assert_eq!(
                on(&tiers.budget)
                    .iter()
                    .map(|(id, min)| (id.as_str(), *min))
                    .collect::<Vec<_>>(),
                vec![
                    ("pseudo.pseudo_total_life", Some(32.0)),
                    ("pseudo.pseudo_total_dexterity", Some(15.0)),
                    ("explicit.stat_1202301673", Some(1.0)),
                ]
            );
            assert_eq!(tiers.budget.category.as_deref(), Some("armour.gloves"));
            // The gloves' "41% increased Evasion Rating" and desecrated "94% increased
            // Evasion Rating": the trade list keeps desecrated mods in their own group, so
            // Recommended asks for the explicit 41% only (at least 36%), which these very
            // gloves have, not the 135% sum (at least 121%) that missed them.
            assert!(item.modifiers.iter().any(|m| m.desecrated));
            let evasion = |f: &TradeFilters| {
                f.stats
                    .iter()
                    .find(|s| s.enabled && s.id == "explicit.stat_124859000")
                    .and_then(|s| s.min)
            };
            assert_eq!(evasion(&tiers.recommended), Some(36.0));
            assert_eq!(evasion(&tiers.ideal), Some(46.0));
            // Every Recommended minimum is within what the gloves themselves have.
            for stat in tiers.recommended.stats.iter().filter(|s| s.enabled) {
                assert!(
                    stat.min.unwrap_or(0.0) <= stat.value.unwrap_or(0.0),
                    "{}",
                    stat.id
                );
            }
        }
        seen += 1;
    }
    assert_eq!(seen, 3);
}

#[test]
fn test17_summary_gives_each_tier_its_own_total() {
    // What upgrades and the assistant read: each tier's own total with its missing slots.
    let s = test17().summary();
    let r = s.recommended.unwrap();
    assert!((r - 12_889.497_703_610_87).abs() < 1e-6);
    assert_eq!((s.compared_slots, s.not_compared), (7, 7));
    assert!(s.partial);
    assert_eq!(s.recommended_own, s.recommended);
    assert_eq!(s.budget_own, s.budget);
    assert_eq!((s.budget_missing, s.recommended_missing), (4, 7));
}

mod sanity;
