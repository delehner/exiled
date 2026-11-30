//! Adapters from this crate's types to the shared domain layer (`crates/domain`, ADR 0009),
//! so other features read prices without depending on `pricing`. Conversions plus one
//! accessor ([`Pricer::rates_snapshot`]) on the existing poe2scout refresh: no new request.

use std::sync::Arc;

use domain::{BuildCostSummary, Price, PriceOrigin, Rates, SlotCostSummary};

use crate::{BuildCost, PriceSource, Pricer, Quote, Snapshot, TierOutcome};

impl Pricer {
    /// The poe2scout snapshot, for features that need [`Rates`] (craft costs, upgrade
    /// ranking, the agent). Refreshed when stale, exactly as a price check does (at most
    /// once per `Config::refresh`); never touches the trade API. `None` when poe2scout is
    /// unavailable.
    pub async fn rates_snapshot(&self) -> Option<Arc<Snapshot>> {
        self.rates().await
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
        let origin = if self.source == "poe2scout" {
            PriceOrigin::Poe2scout
        } else {
            PriceOrigin::Trade
        };
        Price {
            origin,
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
                    budget: base(&slot.tiers.budget),
                    recommended: base(&slot.tiers.recommended),
                    ideal: base(&slot.tiers.ideal),
                })
                .collect(),
            budget: total(self.totals.budget.value),
            recommended: total(self.totals.recommended.value),
            ideal: total(self.totals.ideal.value),
            partial: self.stopped.is_some(),
        }
    }
}

fn base(outcome: &TierOutcome) -> Option<f64> {
    match outcome {
        TierOutcome::Priced { base, .. } => *base,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{Entry, PerTier, SlotCost, TierTotal};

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
    fn build_cost_summary_keeps_base_values_and_marks_partial_runs() {
        let priced = TierOutcome::Priced {
            value: 1.0,
            unit: "Divine Orb".into(),
            base: Some(200.0),
            listings: Some(10),
            url: None,
        };
        let cost = BuildCost {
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
            }],
            totals: PerTier {
                budget: TierTotal {
                    value: 200.0,
                    missing: 0,
                },
                ..PerTier::default()
            },
            trade_enabled: true,
            searches: 1,
            stopped: Some("cancelled".into()),
        };
        let summary = cost.summary();
        assert!(summary.partial);
        assert_eq!(summary.budget, Some(200.0));
        assert_eq!(summary.slots[0].budget, Some(200.0));
        assert_eq!(summary.slots[0].recommended, None);
        assert_eq!(summary.slots[0].origin, Some(PriceOrigin::Trade));
    }
}
