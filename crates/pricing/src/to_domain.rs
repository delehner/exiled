//! Adapters from this crate's types to the shared domain layer (`crates/domain`, ADR 0009),
//! so other features read prices without depending on `pricing`. Conversions plus one
//! accessor ([`Pricer::rates_snapshot`]) on the existing poe2scout refresh: no new request.

use std::sync::Arc;

use domain::{BuildCostSummary, Price, PriceOrigin, Rates, SlotCostSummary};

use crate::{BuildCost, PriceSource, Pricer, Quote, Snapshot};

impl Pricer {
    /// The poe2scout snapshot, for features that need [`Rates`] (craft costs, upgrade
    /// ranking, the agent). Refreshed when stale, exactly as a price check does (at most
    /// once per `Config::refresh`); never touches the trade API. `None` when poe2scout is
    /// unavailable.
    pub async fn rates_snapshot(&self) -> Option<Arc<Snapshot>> {
        self.rates().await
    }

    /// The poe2scout snapshot already in memory (of the target league), without any
    /// request: for reads that must not refresh anything (opening Wealth).
    pub fn cached_rates(&self) -> Option<Arc<Snapshot>> {
        self.matching()
    }
}

impl Rates for Snapshot {
    fn league(&self) -> &str {
        &self.league
    }

    fn base_unit(&self) -> &str {
        &self.unit
    }

    fn divine_price(&self) -> Option<f64> {
        self.divine_price
    }

    fn value_of(&self, currency: &str) -> Option<f64> {
        self.currency_value(currency)
    }
}

impl Quote {
    /// The quote as a domain [`Price`]; `rates` (the poe2scout snapshot) fills
    /// `base_value` when given.
    pub fn to_price(&self, rates: Option<&dyn Rates>) -> Price {
        Price {
            origin: QuoteSource::of(self).origin(),
            league: Some(self.league.clone()),
            value: self.value,
            unit: self.unit.clone(),
            low: self.low,
            high: self.high,
            base_value: rates.and_then(|r| r.to_base(self.value, &self.unit)),
            listings: self.volume,
            url: self.source_url.clone(),
        }
    }
}

impl BuildCost {
    /// The build price reduced to what upgrades and the agent read.
    pub fn summary(&self) -> BuildCostSummary {
        let total = |value: f64| self.unit.as_ref().map(|_| value);
        BuildCostSummary {
            league: self.league.clone(),
            unit: self.unit.clone(),
            divine_price: self.divine_price,
            slots: self
                .slots
                .iter()
                .map(|slot| SlotCostSummary {
                    slots: slot.slots.clone(),
                    name: slot.name.clone(),
                    origin: match slot.source {
                        PriceSource::Poe2scout => Some(PriceOrigin::Poe2scout),
                        PriceSource::Trade => Some(PriceOrigin::Trade),
                        PriceSource::None => None,
                    },
                    // As shown: trusted prices only, a tier never above a higher one
                    // (`BuildCost::settle`).
                    budget: slot.price.budget,
                    recommended: slot.price.recommended,
                    ideal: slot.price.ideal,
                })
                .collect(),
            // Each tier's own total over its trusted prices (`BuildCost::settle`); the
            // slots it misses are in `*_missing`.
            budget: total(self.totals.budget.value),
            recommended: total(self.totals.recommended.value),
            ideal: total(self.totals.ideal.value),
            compared_slots: self.compared_slots,
            not_compared: self.slots.len().saturating_sub(self.compared_slots),
            budget_own: total(self.totals.budget.value),
            recommended_own: total(self.totals.recommended.value),
            ideal_own: total(self.totals.ideal.value),
            budget_missing: self.totals.budget.missing,
            recommended_missing: self.totals.recommended.missing,
            ideal_missing: self.totals.ideal.missing,
            partial: self.stopped.is_some()
                || self.totals.budget.missing > 0
                || self.totals.recommended.missing > 0
                || self.totals.ideal.missing > 0,
        }
    }
}

/// The sources a [`Quote`] can come from. `Quote::source` stays a string because the UI
/// shows it as is; this is the one place that reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteSource {
    Poe2scout,
    /// The trade API (`"trade"`), or any other rare source (test fakes).
    RareSource,
}

impl QuoteSource {
    fn of(quote: &Quote) -> Self {
        match quote.source.as_str() {
            "poe2scout" | "poe.ninja" | "pin" => QuoteSource::Poe2scout,
            _ => QuoteSource::RareSource,
        }
    }

    fn origin(self) -> PriceOrigin {
        match self {
            QuoteSource::Poe2scout => PriceOrigin::Poe2scout,
            QuoteSource::RareSource => PriceOrigin::Trade,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{Entry, PerTier, SlotCost, TierOutcome, TierTotal};

    fn snapshot() -> Snapshot {
        let mut currency = HashMap::new();
        currency.insert(
            "Chaos Orb".to_string(),
            Entry {
                price: 10.0,
                low: None,
                high: None,
                volume: None,
            },
        );
        Snapshot {
            league: "Standard".into(),
            unit: "Exalted Orb".into(),
            divine_price: Some(200.0),
            currency,
            uniques: HashMap::new(),
            icons: HashMap::new(),
        }
    }

    #[test]
    fn snapshot_is_the_rates() {
        let snap = snapshot();
        assert_eq!(snap.base_unit(), "Exalted Orb");
        assert_eq!(snap.to_base(2.0, "Chaos Orb"), Some(20.0));
        assert_eq!(snap.to_base(1.5, "Divine Orb"), Some(300.0));
    }

    #[test]
    fn quote_becomes_a_price_in_base_units() {
        let quote = Quote {
            icon: None,
            fetched_at: None,
            ninja_unreachable: false,
            ninja_pair: None,
            samples: Vec::new(),
            source: "trade".into(),
            source_url: Some("https://example.invalid/search".into()),
            league: "Standard".into(),
            value: 2.0,
            unit: "Divine Orb".into(),
            low: Some(1.5),
            high: Some(3.0),
            volume: Some(10),
            skipped_mods: Vec::new(),
            filters: None,
        };
        let snap = snapshot();
        let price = quote.to_price(Some(&snap));
        assert_eq!(price.origin, PriceOrigin::Trade);
        assert_eq!(price.base_value, Some(400.0));
        assert_eq!(quote.to_price(None).base_value, None);
    }

    #[test]
    fn missing_slots_make_a_finished_run_partial() {
        let cost = BuildCost {
            league: None,
            unit: Some("Exalted Orb".into()),
            divine_price: None,
            slots: Vec::new(),
            totals: PerTier {
                budget: TierTotal {
                    value: 10.0,
                    missing: 0,
                    doubtful: 0,
                },
                recommended: TierTotal {
                    value: 10.0,
                    missing: 2,
                    doubtful: 0,
                },
                ideal: TierTotal::default(),
            },
            trade_enabled: true,
            searches: 3,
            stopped: None,
            stopped_text: None,
            priced_at: 0,
            reused: 0,
            compared_slots: 0,
            newest_price_at: None,
            mixed_runs: false,
        };
        let summary = cost.summary();
        assert!(summary.partial);
        assert_eq!(summary.recommended_missing, 2);
    }

    #[test]
    fn poe2scout_quotes_keep_their_origin() {
        let quote = Quote {
            icon: None,
            fetched_at: None,
            ninja_unreachable: false,
            ninja_pair: None,
            samples: Vec::new(),
            source: "poe2scout".into(),
            source_url: None,
            league: "Standard".into(),
            value: 1.0,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            volume: None,
            skipped_mods: Vec::new(),
            filters: None,
        };
        assert_eq!(quote.to_price(None).origin, PriceOrigin::Poe2scout);
    }

    #[test]
    fn build_cost_summary_keeps_base_values_and_marks_partial_runs() {
        let priced = TierOutcome::Priced {
            value: 1.0,
            unit: "Divine Orb".into(),
            base: Some(200.0),
            listings: Some(10),
            url: None,
            at: None,
            low: None,
        };
        let mut cost = BuildCost {
            league: Some("Standard".into()),
            unit: Some("Exalted Orb".into()),
            divine_price: Some(200.0),
            slots: vec![SlotCost {
                slots: vec!["Helmet".into()],
                name: "Helm".into(),
                rarity: item_parser::Rarity::Rare,
                source: PriceSource::Trade,
                tiers: PerTier {
                    budget: priced.clone(),
                    recommended: TierOutcome::Pending,
                    ideal: TierOutcome::TradeDisabled,
                },
                skipped_mods: Vec::new(),
                price: PerTier::default(),
                level: None,
                doubt: PerTier::default(),
            }],
            totals: PerTier {
                budget: TierTotal {
                    value: 200.0,
                    missing: 0,
                    doubtful: 0,
                },
                ..PerTier::default()
            },
            trade_enabled: true,
            searches: 1,
            stopped: Some("cancelled".into()),
            stopped_text: None,
            priced_at: 0,
            reused: 0,
            compared_slots: 0,
            newest_price_at: None,
            mixed_runs: false,
        };
        cost.settle();
        let summary = cost.summary();
        assert!(summary.partial);
        assert_eq!(summary.budget_missing, 0);
        assert_eq!(summary.budget_own, Some(200.0));
        // Each tier's own total; the slot is not priced in every tier.
        assert_eq!(summary.budget, Some(200.0));
        assert_eq!((summary.compared_slots, summary.not_compared), (0, 1));
        assert_eq!(summary.slots[0].budget, Some(200.0));
        assert_eq!(summary.slots[0].recommended, None);
        assert_eq!(summary.slots[0].origin, Some(PriceOrigin::Trade));
    }
}
