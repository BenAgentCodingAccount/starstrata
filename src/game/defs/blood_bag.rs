//! What a blood bag is (`items.ron`'s `blood_bag`): the donor's type and
//! how much it holds (`docs/design/medical.md`, decisions 5 and 12).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::BloodType;

/// A blood bag's blood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodBagDef {
    /// The donor's type: what a transfusion from it gives.
    pub blood_type: BloodType,
    /// How much a full one holds, in hundredths of a unit.
    pub capacity: u32,
}

impl Defs {
    /// Check the items' `blood_bag`: each holds some blood and doesn't
    /// stack (each keeps its own amount).
    pub(super) fn validate_blood_bags(&self) -> Result<(), String> {
        for item in &self.items {
            let Some(bag) = &item.blood_bag else { continue };
            if bag.capacity == 0 || item.max_stack != 1 {
                return Err(format!(
                    "items.ron: {}'s blood_bag must hold some blood, and it must not stack",
                    item.name
                ));
            }
        }
        Ok(())
    }
}
