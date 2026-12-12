//! Currency units for budgets and money shown in the overlay.
//!
//! Every amount the app computes is in poe2scout's base currency (exalted in PoE 2). The
//! player picks the unit a view shows money in and types budgets in (Chaos, Exalted,
//! Divine, or another currency poe2scout prices); amounts are converted with the same
//! poe2scout snapshot the prices come from. A budget is converted once, at the command
//! boundary, to the unit the planner or the upgrades expect, so units never mix.
//!
//! [`UnitPrefs`] is what `settings.json` keeps: a global default and the last choice of
//! each view.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Error, Pricer, Snapshot};

/// Offered first, in this order: the three currencies budgets are usually thought in.
pub const MAIN_UNITS: &[&str] = &["Chaos Orb", "Exalted Orb", "Divine Orb"];
/// Offered after the main ones, when poe2scout prices them.
pub const OTHER_UNITS: &[&str] = &[
    "Mirror of Kalandra",
    "Orb of Annulment",
    "Fracturing Orb",
    "Perfect Exalted Orb",
    "Perfect Chaos Orb",
    "Vaal Orb",
    "Regal Orb",
    "Orb of Alchemy",
    "Gemcutter's Prism",
    "Artificer's Orb",
    "Orb of Augmentation",
    "Orb of Transmutation",
];
/// Longest unit name accepted in the settings (currency names are much shorter).
const MAX_UNIT_LEN: usize = 64;

/// The views that show money or take a budget, each with its own last unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitView {
    Craft,
    Upgrades,
    BuildCost,
    Wealth,
}

/// The player's units: a global default (Settings) and the last choice per view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnitPrefs {
    /// Unit of a view the player never changed.
    pub default_unit: String,
    /// Last unit picked in each view. Unknown views in the file are dropped.
    #[serde(deserialize_with = "known_views")]
    pub views: BTreeMap<UnitView, String>,
}

impl Default for UnitPrefs {
    /// Divines, except the Craft view's budget, which was in exalted before units could be
    /// chosen (so a player's habit and an old settings file keep meaning the same).
    fn default() -> Self {
        Self {
            default_unit: "Divine Orb".into(),
            views: BTreeMap::from([(UnitView::Craft, "Exalted Orb".into())]),
        }
    }
}

impl UnitPrefs {
    /// The unit `view` uses.
    pub fn unit(&self, view: UnitView) -> &str {
        self.views.get(&view).unwrap_or(&self.default_unit)
    }

    /// Names trimmed; blank or overlong ones go back to the default (global) or are
    /// dropped (per view, so the view follows the global default).
    pub fn sanitized(self) -> Self {
        let clean = |u: &str| {
            let u = u.trim();
            (!u.is_empty() && u.len() <= MAX_UNIT_LEN && !u.chars().any(char::is_control))
                .then(|| u.to_string())
        };
        Self {
            default_unit: clean(&self.default_unit).unwrap_or_else(|| Self::default().default_unit),
            views: self
                .views
                .into_iter()
                .filter_map(|(v, u)| clean(&u).map(|u| (v, u)))
                .collect(),
        }
    }
}

/// Reads the per-view map, skipping views this version does not know (a newer app's file).
fn known_views<'de, D>(deserializer: D) -> Result<BTreeMap<UnitView, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
    Ok(raw
        .into_iter()
        .filter_map(|(k, v)| {
            let view = serde_json::from_value::<UnitView>(serde_json::Value::String(k)).ok()?;
            Some((view, v.as_str()?.to_string()))
        })
        .collect())
}

/// One unit and its price, for the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnitRate {
    pub name: String,
    /// One unit in [`CurrencyRates::unit`].
    pub value: f64,
}

/// The units the overlay offers and their prices, from the poe2scout snapshot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CurrencyRates {
    pub league: String,
    /// poe2scout base currency every amount is in.
    pub unit: String,
    pub divine_price: Option<f64>,
    /// [`MAIN_UNITS`], then [`OTHER_UNITS`], each only when priced.
    pub units: Vec<UnitRate>,
    /// Icon URL on GGG's CDN by name (currencies, uniques, the base unit), as poe2scout
    /// links them. Only URLs of the icon cache's allowlist are ever fetched.
    pub icons: BTreeMap<String, String>,
}

impl CurrencyRates {
    /// Adds the icon URLs `extra` has for names the rates do not (never replaces one).
    pub fn fill_icons(&mut self, extra: &std::collections::HashMap<String, String>) {
        for (name, url) in extra {
            self.icons
                .entry(name.clone())
                .or_insert_with(|| url.clone());
        }
    }
}

impl Snapshot {
    /// `amount` of `from` in `to` (full currency names), at this snapshot's prices. `None`
    /// when either has no price.
    pub fn convert(&self, amount: f64, from: &str, to: &str) -> Option<f64> {
        if from == to {
            return Some(amount);
        }
        let from = self.currency_value(from)?;
        let to = self.currency_value(to).filter(|v| *v > 0.0)?;
        Some(amount * from / to)
    }

    /// The units to offer and their prices.
    pub fn rates(&self) -> CurrencyRates {
        CurrencyRates {
            league: self.league.clone(),
            unit: self.unit.clone(),
            divine_price: self.divine_price,
            units: MAIN_UNITS
                .iter()
                .chain(OTHER_UNITS)
                .filter_map(|name| {
                    self.currency_value(name).map(|value| UnitRate {
                        name: (*name).to_string(),
                        value,
                    })
                })
                .collect(),
            icons: self
                .icons
                .iter()
                .map(|(name, url)| (name.clone(), url.clone()))
                .collect(),
        }
    }
}

/// Every price of the poe2scout snapshot, by name, for the loot filter's price tiers.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceLists {
    pub league: String,
    /// poe2scout base currency every price is in.
    pub unit: String,
    pub divine_price: Option<f64>,
    /// Currency and similar stackable items.
    pub currency: Vec<(String, f64)>,
    pub uniques: Vec<(String, f64)>,
}

impl Snapshot {
    /// All prices by name, sorted by name (a stable order for the filter's text).
    pub fn price_lists(&self) -> PriceLists {
        let list = |map: &std::collections::HashMap<String, crate::Entry>| {
            let mut v: Vec<(String, f64)> = map
                .iter()
                .map(|(n, e)| (n.clone(), e.price))
                .filter(|(_, p)| p.is_finite() && *p > 0.0)
                .collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        };
        PriceLists {
            league: self.league.clone(),
            unit: self.unit.clone(),
            divine_price: self.divine_price,
            currency: list(&self.currency),
            uniques: list(&self.uniques),
        }
    }
}

impl Pricer {
    /// The poe2scout prices by name (refreshed when stale). No trade request.
    pub async fn price_lists(&self) -> Result<PriceLists, Error> {
        let snap = self.rates().await.ok_or_else(scout_down)?;
        Ok(snap.price_lists())
    }

    /// The units and their prices (poe2scout, refreshed when stale). No trade request.
    /// Icon URLs of the trade site's static data (see [`RarePriceSource::static_icons`]). The
    /// caller decides whether the trade site may be asked (the trade setting).
    pub async fn static_icons(
        &self,
    ) -> Result<std::sync::Arc<std::collections::HashMap<String, String>>, Error> {
        self.rare.static_icons().await
    }

    pub async fn currency_rates(&self) -> Result<CurrencyRates, Error> {
        let snap = self.rates().await.ok_or_else(scout_down)?;
        Ok(snap.rates())
    }

    /// A budget typed in `from`, in `to`, at the current poe2scout prices. Refused (never
    /// guessed) when a unit has no price.
    pub async fn convert(&self, amount: f64, from: &str, to: &str) -> Result<f64, Error> {
        if from == to {
            return Ok(amount);
        }
        let snap = self.rates().await.ok_or_else(scout_down)?;
        convert_or_refuse(&snap, amount, from, to)
    }
}

impl Snapshot {
    /// A snapshot with only currency prices (in `unit`), for tests of code that converts
    /// with one (no uniques).
    pub fn with_currency_prices(
        league: &str,
        unit: &str,
        divine_price: Option<f64>,
        prices: impl IntoIterator<Item = (String, f64)>,
    ) -> Self {
        Snapshot {
            league: league.into(),
            unit: unit.into(),
            divine_price,
            currency: prices
                .into_iter()
                .map(|(name, price)| {
                    (
                        name,
                        crate::Entry {
                            price,
                            low: None,
                            high: None,
                            volume: None,
                        },
                    )
                })
                .collect(),
            uniques: std::collections::HashMap::new(),
            icons: std::collections::HashMap::new(),
        }
    }

    /// A budget typed in `from`, in `to`, at this snapshot's prices: refused (never
    /// guessed) when a unit has no price or the amount is negative or not finite. Callers
    /// convert with the same snapshot their planner prices with.
    pub fn budget_in(&self, amount: f64, from: &str, to: &str) -> Result<f64, Error> {
        convert_or_refuse(self, amount, from, to)
    }

    /// [`Snapshot::budget_in`] to this snapshot's base currency.
    pub fn budget_to_base(&self, amount: f64, from: &str) -> Result<f64, Error> {
        convert_or_refuse(self, amount, from, &self.unit)
    }
}

fn scout_down() -> Error {
    Error::ScoutUnavailable("no currency prices to convert the budget with".into())
}

fn convert_or_refuse(snap: &Snapshot, amount: f64, from: &str, to: &str) -> Result<f64, Error> {
    if !amount.is_finite() || amount < 0.0 {
        return Err(Error::Unit("the budget must be zero or more".into()));
    }
    snap.convert(amount, from, to).ok_or_else(|| {
        let missing = if snap.currency_value(from).is_none() {
            from
        } else {
            to
        };
        Error::Unit(format!(
            "poe2scout has no price for {missing} to convert the budget"
        ))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn price_lists_are_sorted_and_skip_unusable_prices() {
        let snap = Snapshot::with_currency_prices(
            "L",
            "Exalted Orb",
            Some(100.0),
            [
                ("Divine Orb".to_string(), 100.0),
                ("Chaos Orb".to_string(), 12.0),
                ("Broken".to_string(), 0.0),
                ("Nan".to_string(), f64::NAN),
            ],
        );
        let lists = snap.price_lists();
        assert_eq!(
            lists.currency,
            [
                ("Chaos Orb".to_string(), 12.0),
                ("Divine Orb".to_string(), 100.0)
            ]
        );
        assert!(lists.uniques.is_empty());
        assert_eq!(
            (lists.league.as_str(), lists.divine_price),
            ("L", Some(100.0))
        );
    }

    use std::collections::HashMap;

    use super::*;
    use crate::Entry;

    fn snap() -> Snapshot {
        let entry = |price| Entry {
            price,
            low: None,
            high: None,
            volume: None,
        };
        Snapshot {
            league: "Standard".into(),
            unit: "Exalted Orb".into(),
            divine_price: Some(200.0),
            currency: HashMap::from([
                ("Chaos Orb".to_string(), entry(8.0)),
                ("Regal Orb".to_string(), entry(0.5)),
                ("Mirror of Kalandra".to_string(), entry(0.0)),
            ]),
            uniques: HashMap::new(),
            icons: HashMap::new(),
        }
    }

    #[test]
    fn converts_between_units() {
        let s = snap();
        assert_eq!(s.convert(2.0, "Divine Orb", "Exalted Orb"), Some(400.0));
        assert_eq!(s.convert(400.0, "Exalted Orb", "Divine Orb"), Some(2.0));
        assert_eq!(s.convert(25.0, "Chaos Orb", "Divine Orb"), Some(1.0));
        assert_eq!(s.convert(1.0, "Divine Orb", "Chaos Orb"), Some(25.0));
        assert_eq!(s.convert(3.0, "Regal Orb", "Regal Orb"), Some(3.0));
        assert_eq!(s.convert(1.0, "Unknown Orb", "Exalted Orb"), None);
        assert_eq!(
            s.convert(1.0, "Exalted Orb", "Mirror of Kalandra"),
            None,
            "a zero price is no price"
        );
    }

    #[test]
    fn budgets_are_refused_rather_than_guessed() {
        let s = snap();
        assert_eq!(
            convert_or_refuse(&s, 50.0, "Chaos Orb", "Exalted Orb").unwrap(),
            400.0
        );
        let err = convert_or_refuse(&s, 1.0, "Unknown Orb", "Exalted Orb").unwrap_err();
        assert!(err.to_string().contains("Unknown Orb"), "{err}");
        assert!(convert_or_refuse(&s, -1.0, "Chaos Orb", "Exalted Orb").is_err());
        assert!(convert_or_refuse(&s, f64::NAN, "Chaos Orb", "Exalted Orb").is_err());
    }

    #[test]
    fn offers_main_units_first_and_only_priced_ones() {
        let names: Vec<String> = snap().rates().units.into_iter().map(|u| u.name).collect();
        assert_eq!(
            names,
            ["Chaos Orb", "Exalted Orb", "Divine Orb", "Regal Orb"]
        );
    }

    #[test]
    fn prefs_default_and_per_view() {
        let prefs = UnitPrefs::default();
        assert_eq!(prefs.unit(UnitView::Upgrades), "Divine Orb");
        assert_eq!(prefs.unit(UnitView::Craft), "Exalted Orb");
        let mut prefs = prefs;
        prefs.views.insert(UnitView::Wealth, "Chaos Orb".into());
        assert_eq!(prefs.unit(UnitView::Wealth), "Chaos Orb");
    }

    #[test]
    fn prefs_migrate_from_old_and_hand_edited_files() {
        // A settings file from before units: no field at all.
        #[derive(Deserialize)]
        struct Settings {
            #[serde(default)]
            currency_units: UnitPrefs,
        }
        let old: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!(old.currency_units, UnitPrefs::default());

        // Partial, with an unknown view and a bad value.
        let prefs: UnitPrefs = serde_json::from_str(
            r#"{"views":{"build_cost":"Chaos Orb","future_view":"Exalted Orb","wealth":3}}"#,
        )
        .unwrap();
        assert_eq!(prefs.default_unit, "Divine Orb");
        assert_eq!(
            prefs.views,
            BTreeMap::from([(UnitView::BuildCost, "Chaos Orb".to_string())])
        );

        let prefs = UnitPrefs {
            default_unit: "  ".into(),
            views: BTreeMap::from([
                (UnitView::Craft, " Chaos Orb ".to_string()),
                (UnitView::Upgrades, String::new()),
            ]),
        }
        .sanitized();
        assert_eq!(prefs.default_unit, "Divine Orb");
        assert_eq!(prefs.unit(UnitView::Craft), "Chaos Orb");
        assert_eq!(prefs.unit(UnitView::Upgrades), "Divine Orb");

        let json = serde_json::to_value(UnitPrefs::default()).unwrap();
        assert_eq!(json["views"]["craft"], "Exalted Orb");
    }
}
