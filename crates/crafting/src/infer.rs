//! Which method turned one item into another (for recording crafts the player makes).

use serde::Serialize;

use crate::engine::{Engine, Error, State};
use crate::target::Item;

/// One candidate explanation of an observed change.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Inference {
    pub method: String,
    pub name: String,
    /// P(the observed result | the item before, this method): rarity and the set of mods
    /// must match; for methods that reroll values, the chance of the exact values kept mods
    /// show (others must leave those values alone). Under the current weights, so an estimate.
    pub likelihood: f64,
    /// With the prior given to [`Engine::infer_with_prior`] (uniform for [`Engine::infer`]).
    pub posterior: f64,
}

/// Rarity and mods (with fractured flags), values aside.
fn shape(st: &State) -> (crate::Rarity, Vec<(usize, bool)>) {
    let mut mods: Vec<(usize, bool)> = st.mods.iter().map(|i| (i.m, i.fractured)).collect();
    mods.sort_unstable();
    (st.rarity, mods)
}

impl Engine {
    /// The methods that could have turned `before` into `after`, most likely first, with
    /// every method in the data equally likely beforehand; methods that can't explain the
    /// change are left out. Empty when nothing changed or no method fits.
    ///
    /// A uniform prior favours deterministic methods: an essence whose mod appeared explains
    /// the change with likelihood 1 and dominates a random orb that could also have added it.
    /// Pass how often the player uses each method to [`Engine::infer_with_prior`] when known.
    pub fn infer(&self, before: &Item, after: &Item) -> Result<Vec<Inference>, Error> {
        self.infer_with_prior(before, after, &|_| 1.0)
    }

    /// [`Engine::infer`] with a prior weight per method id (need not sum to 1; 0 rules out).
    ///
    /// The likelihood is computed for the observed result directly: only branches that add
    /// mods present on `after` are followed, so even alchemy stays small.
    pub fn infer_with_prior(
        &self,
        before: &Item,
        after: &Item,
        prior: &dyn Fn(&str) -> f64,
    ) -> Result<Vec<Inference>, Error> {
        if before.base != after.base || before.item_level != after.item_level {
            return Err(Error::InvalidItem(
                "before and after must be the same base and item level".into(),
            ));
        }
        let (ctx, b) = self.load(before)?;
        let (_, a) = self.load(after)?;
        if a == b {
            return Ok(Vec::new());
        }
        let want = shape(&a);
        let keep: Vec<usize> = a.mods.iter().map(|i| i.m).collect();
        let split = self.roll_split(&ctx, &[]);
        // Mods on both items, by mod, with their values before and after.
        let kept: Vec<(usize, bool, &Vec<i32>, &Vec<i32>)> = b
            .mods
            .iter()
            .filter_map(|bi| {
                a.mods
                    .iter()
                    .find(|ai| ai.m == bi.m)
                    .map(|ai| (bi.m, bi.fractured, &bi.vals, &ai.vals))
            })
            .collect();
        let values_changed = kept.iter().any(|(_, _, x, y)| x != y);

        let mut out = Vec::new();
        for (mi, def) in self.methods().iter().enumerate() {
            let weight = prior(&def.id);
            if weight.is_nan() || weight <= 0.0 || self.final_rarity(mi, b.rarity) != a.rarity {
                continue;
            }
            let Ok(dist) = self.apply_exact(&ctx, &b, mi, &split, Some(&keep), &[]) else {
                continue;
            };
            let mut likelihood: f64 = dist
                .iter()
                .filter(|(s, _)| shape(s) == want)
                .map(|(_, p)| p)
                .sum();
            if self.rerolls_values(mi) {
                // Chance of these exact values on the rerolled (not fractured) mods.
                for (m, fractured, x, y) in &kept {
                    if *fractured {
                        if x != y {
                            likelihood = 0.0;
                        }
                    } else {
                        likelihood /= self.spans(*m);
                    }
                }
            } else if values_changed {
                likelihood = 0.0;
            }
            if likelihood > 0.0 {
                out.push(Inference {
                    method: def.id.clone(),
                    name: def.name.clone(),
                    likelihood,
                    posterior: likelihood * weight,
                });
            }
        }
        let total: f64 = out.iter().map(|i| i.posterior).sum();
        for i in &mut out {
            i.posterior /= total;
        }
        out.sort_by(|x, y| {
            y.posterior
                .total_cmp(&x.posterior)
                .then_with(|| x.method.cmp(&y.method))
        });
        Ok(out)
    }
}
