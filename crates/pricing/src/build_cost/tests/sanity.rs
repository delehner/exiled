//! Sanity harness of the build cost (change `pricing-sanity`, test20): the real PoB build
//! priced against anonymised listing sets (`tests/fixtures/listings_sanity.json`) through
//! the real listing summary, plus property-style runs over generated sets. It checks that
//! the tiers are priced on their own searches and stay in order, that no total collapses
//! into three identical numbers, that price fixers and lone dear listings never reach a
//! total, and that the totals stay bounded for a low-level build.

use serde::Deserialize;
use serde_json::json;

use super::*;
use crate::trade::listings::{self, FetchResponse, currency_name};

#[derive(Debug, Clone, Deserialize)]
struct Fixture {
    /// How far the listing's mods are above the build item's values (1.0 = the same item).
    q: f64,
    amount: f64,
    currency: String,
}

#[derive(Deserialize)]
struct Sets {
    sets: std::collections::BTreeMap<String, Vec<Fixture>>,
}

fn set(name: &str) -> Vec<Fixture> {
    let sets: Sets = serde_json::from_str(&read("listings_sanity.json")).unwrap();
    sets.sets[name].clone()
}

/// Trade source over a listing set: a search matches the listings whose `q` reaches the
/// search's minimums (the highest minimum / item value of its enabled stats), sorted by
/// price as the trade site does, and the first page goes through the real listing summary.
struct Market {
    index: StatIndex,
    listings: Vec<Fixture>,
    searches: std::sync::Mutex<usize>,
}

impl Market {
    fn new(listings: Vec<Fixture>) -> Self {
        Self {
            index: StatIndex::from_response(
                serde_json::from_str(&read("trade_stats.json")).unwrap(),
            ),
            listings,
            searches: std::sync::Mutex::new(0),
        }
    }
}

impl RarePriceSource for Market {
    fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
        Box::pin(async move {
            let RareSearch::Filters(filters) = req.search else {
                panic!("build cost searches with filters");
            };
            *self.searches.lock().unwrap() += 1;
            let need = filters
                .stats
                .iter()
                .filter(|s| s.enabled)
                .filter_map(|s| Some(s.min? / s.value.filter(|v| *v > 0.0)?))
                .fold(0.0, f64::max);
            let rates = req.rates.expect("the snapshot is set");
            let base = |l: &Fixture| {
                currency_name(&l.currency)
                    .and_then(|n| rates.currency_value(n))
                    .map_or(f64::MAX, |r| l.amount * r)
            };
            let mut hits: Vec<&Fixture> = self
                .listings
                .iter()
                .filter(|l| l.q + 1e-9 >= need)
                .collect();
            hits.sort_by(|a, b| base(a).total_cmp(&base(b)));
            hits.truncate(usize::from(req.options.listings));
            let result: Vec<Value> = hits
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    json!({
                        "id": format!("listing-{i}"),
                        "listing": {
                            "price": {"type": "~price", "amount": l.amount, "currency": l.currency},
                            "account": {"online": null}
                        }
                    })
                })
                .collect();
            let fetch: FetchResponse = serde_json::from_value(json!({ "result": result })).unwrap();
            let summary =
                listings::summarize(&fetch, req.rates, usize::from(req.options.listings))?;
            Ok(crate::trade::trade_quote(
                req.league,
                "https://example.invalid/search",
                summary,
                None,
            ))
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
        Duration::ZERO
    }
}

struct SharedMarket(Arc<Market>);

impl RarePriceSource for SharedMarket {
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

/// The real build priced against `listings`, its items at `level` when given (a levelling
/// character's gear). Returns the result and the searches sent.
async fn run(listings: Vec<Fixture>, level: Option<u32>) -> (BuildCost, usize) {
    let market = Arc::new(Market::new(listings));
    let config = Config {
        league: Some(snapshot().league),
        scout_url: crate::test_server::closed_url(),
        ninja_url: crate::test_server::closed_url(),
        ..Config::default()
    };
    let pricer = Pricer::with_rare_source(config, Box::new(SharedMarket(market.clone())));
    *pricer
        .cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((Instant::now(), Arc::new(snapshot())));
    let mut build = slots();
    if let Some(level) = level {
        for s in &mut build {
            s.item.requirements.level = Some(level);
            s.item.item_level = Some(level);
        }
    }
    let cost = pricer
        .price_build(&build, TRADE_ON, &AtomicBool::new(false), &no_progress)
        .await;
    let searches = *market.searches.lock().unwrap();
    (cost, searches)
}

fn trade_slots(cost: &BuildCost) -> impl Iterator<Item = &SlotCost> {
    cost.slots.iter().filter(|s| s.source == PriceSource::Trade)
}

/// The invariants every result keeps, whatever the listings.
fn check_invariants(cost: &BuildCost, searches: usize) {
    // One search per distinct tier search at most: the fixed request budget (ADR 0006).
    assert_eq!(cost.searches, searches);
    assert!(searches <= 3 * trade_slots(cost).count());
    let divine = cost.divine_price.unwrap();
    for s in &cost.slots {
        // Shown prices keep the tier order on every slot.
        let p = &s.price;
        if let (Some(b), Some(r)) = (p.budget, p.recommended) {
            assert!(b <= r, "{}: budget {b} > recommended {r}", s.name);
        }
        if let (Some(r), Some(i)) = (p.recommended, p.ideal) {
            assert!(r <= i, "{}: recommended {r} > ideal {i}", s.name);
        }
        for tier in Tier::ALL {
            let shown = *s.price.get(tier);
            let doubt = *s.doubt.get(tier);
            // A doubtful price is never summed.
            assert!(doubt.is_none() || shown.is_none(), "{} {tier:?}", s.name);
            if let (Some(v), TierOutcome::Priced { listings, .. }) = (shown, s.tiers.get(tier)) {
                assert!(v.is_finite() && v > 0.0);
                if s.source == PriceSource::Trade {
                    assert!(listings.unwrap_or(0) >= MIN_LISTINGS, "{} {tier:?}", s.name);
                    // Within the level's bound unless the signal is strong.
                    if let Some(cap) = sanity_cap(s.level, s.rarity)
                        && listings.unwrap_or(0) < STRONG_LISTINGS
                    {
                        let own = match s.tiers.get(tier) {
                            TierOutcome::Priced { base, .. } => base.unwrap(),
                            _ => unreachable!(),
                        };
                        assert!(own / divine <= cap, "{} {tier:?}: {own}", s.name);
                    }
                }
            }
        }
    }
    // Each total is the sum of its tier's shown prices, with its own missing slots.
    for tier in Tier::ALL {
        let t = cost.totals.get(tier);
        let sum: f64 = cost.slots.iter().filter_map(|s| *s.price.get(tier)).sum();
        assert!((t.value - sum).abs() < 1e-6, "{tier:?}");
        let missing = cost
            .slots
            .iter()
            .filter(|s| s.price.get(tier).is_none())
            .count();
        assert_eq!(t.missing, missing, "{tier:?}");
        assert!(t.doubtful <= t.missing);
    }
}

fn tier_values(cost: &BuildCost) -> (f64, f64, f64) {
    let t = &cost.totals;
    (t.budget.value, t.recommended.value, t.ideal.value)
}

#[test]
fn robust_price_drops_price_fixers_and_reads_a_low_rank() {
    // Ten listings of the same gloves, three price fixers at 1 ex.
    let r = robust_price(&[1.0, 1.0, 1.0, 40.0, 42.0, 45.0, 50.0, 55.0, 60.0, 80.0]).unwrap();
    assert_eq!((r.dropped, r.used), (3, 7));
    assert_eq!((r.value, r.low), (45.0, 40.0));
    // Order does not matter; junk values are ignored.
    let r = robust_price(&[60.0, f64::NAN, 40.0, -1.0, 45.0, 0.0]).unwrap();
    assert_eq!((r.value, r.used, r.dropped), (60.0, 3, 0));
    // Fewer than the rank: the dearest of them (and too few to trust).
    assert_eq!(robust_price(&[5.0]).unwrap().value, 5.0);
    assert_eq!(robust_price(&[]), None);
    // Price fixers are never more than half of the sample.
    let r = robust_price(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 50.0, 60.0]).unwrap();
    assert_eq!(r.dropped, 0);
    assert_eq!(r.value, 1.0);
}

#[test]
fn sanity_caps_follow_level_and_rarity() {
    assert_eq!(sanity_cap(Some(15), Rarity::Rare), Some(2.0));
    assert_eq!(sanity_cap(Some(15), Rarity::Magic), Some(1.0));
    assert_eq!(sanity_cap(Some(50), Rarity::Rare), Some(50.0));
    assert_eq!(sanity_cap(Some(80), Rarity::Rare), None);
    assert_eq!(sanity_cap(None, Rarity::Rare), None);
    assert_eq!(sanity_cap(Some(15), Rarity::Unique), None);
}

#[tokio::test]
async fn realistic_listings_give_three_distinct_ordered_tiers() {
    for level in [None, Some(70)] {
        let (cost, searches) = run(set("realistic"), level).await;
        check_invariants(&cost, searches);
        // Each tier searched on its own targets: the trade slots differ per tier.
        let distinct = trade_slots(&cost)
            .filter(|s| {
                let p = &s.price;
                matches!((p.budget, p.recommended, p.ideal), (Some(b), Some(r), Some(i)) if b < r && r < i)
            })
            .count();
        assert!(distinct > 0, "{level:?}");
        let (b, r, i) = tier_values(&cost);
        assert!(b < r && r < i, "{level:?}: {b} {r} {i}");
        assert!(!(b == r && r == i), "never three identical totals");
        // Only searches that differ are sent; nothing pending.
        assert!(cost.slots.iter().all(|s| {
            Tier::ALL
                .iter()
                .all(|t| !matches!(s.tiers.get(*t), TierOutcome::Pending))
        }));
    }
}

#[tokio::test]
async fn outliers_never_reach_a_total_of_a_levelling_build() {
    let (cost, searches) = run(set("outliers"), Some(15)).await;
    check_invariants(&cost, searches);
    let divine = cost.divine_price.unwrap();
    for s in trade_slots(&cost) {
        // The 900 div listing (with the price fixers next to it) is marked, not summed.
        if let TierOutcome::Priced { base: Some(b), .. } = &s.tiers.ideal
            && b / divine > 100.0
        {
            assert!(s.doubt.ideal.is_some(), "{}", s.name);
            assert_eq!(s.price.ideal, None, "{}", s.name);
        }
        // Bounded: no trusted price of a level-15 rare above its cap.
        for tier in Tier::ALL {
            if let Some(v) = s.price.get(tier) {
                assert!(v / divine <= 2.0, "{} {tier:?}: {v}", s.name);
            }
        }
    }
    // The price fixers' 1 ex never sets a price either: the cheapest trusted price is the
    // real market's.
    for s in trade_slots(&cost) {
        if let Some(v) = s.price.budget {
            assert!(v >= 3.0, "{}: {v}", s.name);
        }
    }
    // Every slot priced in the ideal tier without a trusted price is counted per tier.
    assert!(cost.totals.ideal.doubtful > 0);
    assert!(cost.totals.ideal.missing >= cost.totals.ideal.doubtful);
}

#[tokio::test]
async fn the_same_outliers_without_a_level_still_drop_the_lone_listing() {
    // No level known (a build export without one): the cap does not apply, but a lone
    // dear listing over price fixers is still scattered, and a lone one is too few.
    let (cost, searches) = run(set("outliers"), None).await;
    check_invariants(&cost, searches);
    let divine = cost.divine_price.unwrap();
    for s in trade_slots(&cost) {
        for tier in Tier::ALL {
            if let Some(v) = s.price.get(tier) {
                assert!(v / divine < 100.0, "{} {tier:?}: {v}", s.name);
            }
        }
    }
}

#[tokio::test]
async fn no_listings_leave_every_trade_tier_unpriced() {
    let (cost, searches) = run(set("empty"), Some(15)).await;
    check_invariants(&cost, searches);
    let trade = trade_slots(&cost).count();
    assert!(trade > 0);
    for tier in Tier::ALL {
        assert!(cost.totals.get(tier).missing >= trade, "{tier:?}");
    }
    // Only uniques count, the same in every tier: equal for a real reason, not an artifact.
    let (b, r, i) = tier_values(&cost);
    assert_eq!((b, r), (r, i));
    assert!(trade_slots(&cost).all(|s| s.price == PerTier::default()));
}

#[tokio::test]
async fn partial_listings_show_each_tier_with_its_own_missing() {
    let (cost, searches) = run(set("partial"), Some(15)).await;
    check_invariants(&cost, searches);
    let t = &cost.totals;
    // Nothing above 105% is listed: Ideal has no trade price, and says so per tier.
    assert!(trade_slots(&cost).all(|s| s.price.ideal.is_none()));
    assert!(t.ideal.missing > t.recommended.missing);
    assert!(t.budget.value < t.recommended.value, "{t:?}");
    // Budget and Recommended are not cut down to Ideal's slots.
    assert!(t.recommended.value > t.ideal.value);
}

#[tokio::test]
async fn mixed_currencies_are_converted_and_unknown_ones_dropped() {
    let (cost, searches) = run(set("mixed"), Some(70)).await;
    check_invariants(&cost, searches);
    let (b, r, i) = tier_values(&cost);
    assert!(b < r && r <= i, "{b} {r} {i}");
    for s in trade_slots(&cost) {
        if let TierOutcome::Priced { unit, base, .. } = &s.tiers.budget {
            assert!(base.is_some(), "{} in {unit}", s.name);
        }
    }
}

#[tokio::test]
async fn generated_markets_keep_the_tiers_in_order_and_bounded() {
    // Property-style: many random markets (deterministic seed), each with price fixers,
    // lone dear listings and mixed currencies.
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let currencies = [
        "exalted",
        "exalted",
        "exalted",
        "chaos",
        "divine",
        "weird-shard",
    ];
    for round in 0..40 {
        let n = (next() % 40) as usize;
        let mut listings: Vec<Fixture> = (0..n)
            .map(|_| {
                let q = 0.6 + (next() % 160) as f64 / 100.0;
                let currency = currencies[(next() % currencies.len() as u64) as usize];
                // Price grows with q, in exalted, then expressed in the listing's currency.
                let ex = (q * q * 10.0) * (0.5 + (next() % 100) as f64 / 100.0);
                let amount = match currency {
                    "divine" => (ex / 380.0).max(0.1),
                    "chaos" => (ex / 29.0).max(0.1),
                    _ => ex.max(1.0),
                };
                Fixture {
                    q,
                    amount: (amount * 10.0).round() / 10.0,
                    currency: currency.to_string(),
                }
            })
            .collect();
        // Price fixers and a lone absurd listing now and then.
        for _ in 0..(next() % 4) {
            listings.push(Fixture {
                q: 0.9 + (next() % 120) as f64 / 100.0,
                amount: 1.0,
                currency: "exalted".into(),
            });
        }
        if next() % 2 == 0 {
            listings.push(Fixture {
                q: 1.2 + (next() % 100) as f64 / 100.0,
                amount: 900.0,
                currency: "divine".into(),
            });
        }
        let (cost, searches) = run(listings, Some(15)).await;
        check_invariants(&cost, searches);
        let (b, r, i) = tier_values(&cost);
        let divine = cost.divine_price.unwrap();
        let uniques: f64 = cost
            .slots
            .iter()
            .filter(|s| s.source != PriceSource::Trade)
            .filter_map(|s| s.price.recommended)
            .sum();
        // Bounded: the trade part of every total stays within the level-15 caps.
        let trade = trade_slots(&cost).count() as f64;
        for v in [b, r, i] {
            assert!(
                v - uniques <= trade * 2.0 * divine + 1e-6,
                "round {round}: {v}"
            );
        }
    }
}
