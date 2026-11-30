//! The build as the shared domain layer sees it (`crates/domain`, ADR 0009): who the
//! character is and what each slot should hold. Conversion only, no behaviour.

use domain::{BuildProfile, SlotTarget};

use crate::model::Build;

impl Build {
    /// The build's profile: header and one [`SlotTarget`] per equipped item that
    /// `item_parser` could read, in canonical slot order. Items PoB stored in a form we
    /// could not parse are left out (they are still in [`Build::equipped_items`]).
    pub fn profile(&self) -> BuildProfile {
        let summary = self.summary();
        BuildProfile {
            class_name: summary.class_name,
            ascendancy: summary.ascendancy,
            level: summary.level,
            main_skill: summary.main_skill,
            slots: summary
                .equipment
                .into_iter()
                .filter_map(|e| {
                    let item = e.item?;
                    Some(SlotTarget::from_item(e.slots, &item))
                })
                .collect(),
        }
    }
}
