//! Where mod weights come from, and how sure we are of them.
//!
//! The game files carry no real spawn weights (only "can roll" or not; see
//! `docs/research/crafting-data.md`), so every weight is an estimate. A [`WeightSource`] turns
//! a mod that can roll into a weight plus a [`WeightKind`] that says what the weight rests on;
//! the engine passes that on with every chance ([`Confidence`]) so the UI can show an
//! interval or an "estimate" label.
//!
//! - [`DataWeights`] (default): the dataset's weights as they are.
//! - [`UniformWeights`]: every mod that can roll weighs 1 (the research's default model).
//! - [`FileWeights`]: a `weights.json` of our own observations over a fallback source.
//! - [`ObservedWeights`]: a Dirichlet posterior from local counts (prior pseudo-count plus
//!   times seen), for crafts recorded by the player; the only source with intervals.

use std::collections::HashMap;
use std::fmt::Debug;

use serde::{Deserialize, Serialize};

use crate::data::ModDef;

/// What a weight rests on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WeightKind {
    /// Taken from the dataset (game files: eligibility only).
    Data,
    /// Assumed equal for every mod that can roll.
    Uniform,
    /// From a `weights.json`, backed by `samples` observations (no posterior: no interval).
    File { samples: u32 },
    /// Dirichlet posterior mean: `prior` pseudo-count plus `samples` times seen.
    Posterior { samples: u32, prior: f64 },
}

/// Where a source's weights come from, as a whole. Same variants as
/// `domain::WeightsOrigin`, so the `CraftPlanner` adapter maps them one to one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightsOrigin {
    /// Equal weights for every mod that can roll.
    Uniform,
    /// The dataset's weights (`data/`).
    #[default]
    Data,
    /// Learned on this machine from the player's own crafts.
    Local,
    /// Aggregates downloaded from our backend.
    Server,
}

/// A weight and what it rests on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Weight {
    pub value: f64,
    pub kind: WeightKind,
}

/// Supplies mod weights. Only asked about mods the dataset lets roll on the item (data weight
/// above zero); return a weight of 0 to rule one out.
pub trait WeightSource: Debug + Send + Sync {
    /// `data_weight` is what the dataset says for this item's tags.
    fn weight(&self, m: &ModDef, data_weight: u32) -> Weight;

    /// Where the weights come from, for labels.
    fn origin(&self) -> WeightsOrigin {
        WeightsOrigin::Data
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DataWeights;

impl WeightSource for DataWeights {
    fn weight(&self, _m: &ModDef, data_weight: u32) -> Weight {
        Weight {
            value: f64::from(data_weight),
            kind: WeightKind::Data,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct UniformWeights;

impl WeightSource for UniformWeights {
    fn weight(&self, _m: &ModDef, _data_weight: u32) -> Weight {
        Weight {
            value: 1.0,
            kind: WeightKind::Uniform,
        }
    }

    fn origin(&self) -> WeightsOrigin {
        WeightsOrigin::Uniform
    }
}

/// The `weights.json` format: our own weights for some mods.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeightsFile {
    /// How the weights were obtained (e.g. "observed crafts, 2026-12").
    pub source: String,
    pub weights: Vec<WeightEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeightEntry {
    /// [`ModDef::id`].
    #[serde(rename = "mod")]
    pub mod_id: String,
    pub weight: f64,
    /// Observations behind the weight.
    pub samples: u32,
}

/// Weights from a [`WeightsFile`]; mods it doesn't list use `fallback`.
#[derive(Debug)]
pub struct FileWeights<F: WeightSource> {
    entries: HashMap<String, (f64, u32)>,
    fallback: F,
    origin: WeightsOrigin,
}

impl<F: WeightSource> FileWeights<F> {
    pub fn new(file: &WeightsFile, fallback: F) -> Result<Self, String> {
        let mut entries = HashMap::new();
        for e in &file.weights {
            if !e.weight.is_finite() || e.weight < 0.0 {
                return Err(format!("weight of `{}` must be a number >= 0", e.mod_id));
            }
            if entries
                .insert(e.mod_id.clone(), (e.weight, e.samples))
                .is_some()
            {
                return Err(format!("`{}` listed twice", e.mod_id));
            }
        }
        Ok(Self {
            entries,
            fallback,
            origin: WeightsOrigin::Data,
        })
    }

    /// Labels the file's weights (default [`WeightsOrigin::Data`], a file shipped in `data/`;
    /// [`WeightsOrigin::Server`] for downloaded aggregates).
    pub fn with_origin(mut self, origin: WeightsOrigin) -> Self {
        self.origin = origin;
        self
    }

    pub fn from_json(json: &str, fallback: F) -> Result<Self, String> {
        let file: WeightsFile = serde_json::from_str(json).map_err(|e| e.to_string())?;
        Self::new(&file, fallback)
    }
}

impl<F: WeightSource> WeightSource for FileWeights<F> {
    fn weight(&self, m: &ModDef, data_weight: u32) -> Weight {
        match self.entries.get(&m.id) {
            Some(&(value, samples)) => Weight {
                value,
                kind: WeightKind::File { samples },
            },
            None => self.fallback.weight(m, data_weight),
        }
    }

    fn origin(&self) -> WeightsOrigin {
        self.origin
    }
}

/// Weights keyed by stat template instead of mod id: what the opt-in telemetry learns
/// (from this machine's checks and crafts, or the server aggregates) and the shell hands
/// to the engine. A key is the mod's lines as templates (numbers as `#`) joined by
/// `" / "` (`"+# to maximum Life"`); every tier of a stat shares it.
///
/// Scale-free: the counts behind a key say how often it shows up, not a spawn weight, so
/// a listed key scales the data weight of its mods by its weight over the mean weight of
/// the listed keys (an average key keeps the data weight). Mods no key lists keep the
/// data weight; a listed key with weight 0 rules its mods out.
#[derive(Debug, Clone)]
pub struct TemplateWeights {
    /// Normalized template → (factor, samples).
    factors: HashMap<String, (f64, u32)>,
    origin: WeightsOrigin,
}

impl TemplateWeights {
    /// `entries`: (template key, weight >= 0, samples). Keys are compared after
    /// [`crate::normalize`] (signs and numbers do not matter).
    pub fn new<'a>(
        entries: impl IntoIterator<Item = (&'a str, f64, u32)>,
        origin: WeightsOrigin,
    ) -> Result<Self, String> {
        let mut raw: HashMap<String, (f64, u32)> = HashMap::new();
        for (key, weight, samples) in entries {
            if !weight.is_finite() || weight < 0.0 {
                return Err(format!("weight of `{key}` must be a number >= 0"));
            }
            let e = raw.entry(template_key(key.split(" / "))).or_default();
            e.0 += weight;
            e.1 = e.1.saturating_add(samples);
        }
        let mean = if raw.is_empty() {
            0.0
        } else {
            raw.values().map(|(w, _)| w).sum::<f64>() / raw.len() as f64
        };
        let factors = raw
            .into_iter()
            .map(|(k, (w, n))| (k, (if mean > 0.0 { w / mean } else { 1.0 }, n)))
            .collect();
        Ok(Self { factors, origin })
    }

    /// Keys listed (after normalization).
    pub fn len(&self) -> usize {
        self.factors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.factors.is_empty()
    }
}

/// A mod's lines (or a key's parts) as one comparable key.
fn template_key<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    lines.map(crate::normalize).collect::<Vec<_>>().join(" / ")
}

impl WeightSource for TemplateWeights {
    fn weight(&self, m: &ModDef, data_weight: u32) -> Weight {
        match self.factors.get(&template_key(m.text.split('\n'))) {
            Some(&(factor, samples)) => Weight {
                value: f64::from(data_weight) * factor,
                kind: WeightKind::File { samples },
            },
            None => DataWeights.weight(m, data_weight),
        }
    }

    fn origin(&self) -> WeightsOrigin {
        self.origin
    }
}

/// Dirichlet posterior mean as weights: `prior + times seen` for every mod that can roll.
///
/// Approximation: observations come from different pools (each craft's eligible mods
/// differ), so this is the usual pseudo-count shortcut, not the exact posterior. Good enough
/// to move estimates toward what players see; the samples are reported with each chance.
#[derive(Debug, Clone)]
pub struct ObservedWeights {
    prior: f64,
    counts: HashMap<String, u32>,
}

impl ObservedWeights {
    /// `prior`: pseudo-count every mod starts with (1.0 = uniform prior); must be > 0.
    pub fn new(prior: f64) -> Result<Self, String> {
        if !(prior.is_finite() && prior > 0.0) {
            return Err(format!("prior must be a number > 0, got {prior}"));
        }
        Ok(Self {
            prior,
            counts: HashMap::new(),
        })
    }

    pub fn prior(&self) -> f64 {
        self.prior
    }

    /// Times each mod (by id) was seen being added.
    pub fn counts(&self) -> &HashMap<String, u32> {
        &self.counts
    }

    pub fn observe(&mut self, mod_id: &str) {
        *self.counts.entry(mod_id.to_string()).or_default() += 1;
    }
}

impl WeightSource for ObservedWeights {
    fn weight(&self, m: &ModDef, _data_weight: u32) -> Weight {
        let n = self.counts.get(&m.id).copied().unwrap_or(0);
        Weight {
            value: self.prior + f64::from(n),
            kind: WeightKind::Posterior {
                samples: n,
                prior: self.prior,
            },
        }
    }

    fn origin(&self) -> WeightsOrigin {
        WeightsOrigin::Local
    }
}

/// How far to trust a chance from one random pick.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Confidence {
    /// True unless every weight in the pool is a Dirichlet posterior with at least one
    /// observation behind the pool.
    pub estimate: bool,
    /// Observations behind the pool's weights (0 when none).
    pub samples: u32,
    /// ~95% interval for the chance, only when every weight is a Dirichlet posterior
    /// ([`WeightKind::Posterior`]) and there are observations: the marginal is
    /// Beta(w, W − w), approximated by mean ± 1.96 sd and clamped to [0, 1].
    pub interval: Option<[f64; 2]>,
}

impl Confidence {
    /// For a pick of weight `w` out of a pool whose weights are `pool`.
    pub(crate) fn of(w: f64, pool: &[Weight]) -> Self {
        let total: f64 = pool.iter().map(|x| x.value).sum();
        let mut samples = 0u32;
        let mut posterior = !pool.is_empty();
        for x in pool {
            match x.kind {
                WeightKind::Posterior { samples: s, .. } => samples = samples.saturating_add(s),
                WeightKind::File { samples: s } => {
                    samples = samples.saturating_add(s);
                    posterior = false;
                }
                WeightKind::Data | WeightKind::Uniform => posterior = false,
            }
        }
        let observed = posterior && samples > 0;
        let interval = (observed && total > 0.0).then(|| {
            let p = w / total;
            let sd = (p * (1.0 - p) / (total + 1.0)).sqrt();
            [(p - 1.96 * sd).max(0.0), (p + 1.96 * sd).min(1.0)]
        });
        Self {
            estimate: !observed,
            samples,
            interval,
        }
    }
}
