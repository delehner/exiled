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
    /// With every method in the data equally likely beforehand.
    pub posterior: f64,
}

/// Rarity and mods (with fractured flags), values aside.
fn shape(st: &State) -> (crate::Rarity, Vec<(usize, bool)>) {
    let mut mods: Vec<(usize, bool)> = st.mods.iter().map(|i| (i.m, i.fractured)).collect();
    mods.sort_unstable();
    (st.rarity, mods)
}

impl Engine {
    /// The methods that could have turned `before` into `after`, most likely first; methods
    /// that can't explain the change are left out. Empty when nothing changed or no method
    /// fits (e.g. a currency the data doesn't model).
    pub fn infer(&self, before: &Item, after: &Item) -> Result<Vec<Inference>, Error> {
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
        let split = self.roll_split(&[]);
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
        for (mi, def) in self.data().methods.iter().enumerate() {
            let Ok(dist) = self.apply_exact(&ctx, &b, mi, &split) else {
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
                    posterior: 0.0,
                });
            }
        }
        let total: f64 = out.iter().map(|i| i.likelihood).sum();
        for i in &mut out {
            i.posterior = i.likelihood / total;
        }
        out.sort_by(|x, y| {
            y.likelihood
                .total_cmp(&x.likelihood)
                .then_with(|| x.method.cmp(&y.method))
        });
        Ok(out)
    }
}
