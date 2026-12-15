//! What a medicine item is (`items.ron`'s `medicine`): a pill, a bottle,
//! a syringe or a medipen, and the reagents in it (`docs/design/medical.md`,
//! decision 12).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::{Reagent, Reagents};

/// The kinds of medicine item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MedicineKind {
    /// Swallowed whole: its reagents go to the stomach and soak into the
    /// blood slowly. A stack of them; one is used up each time.
    Pill,
    /// Holds reagents for syringes to draw from and fill.
    Bottle,
    /// Draws from a bottle and injects into the blood, its whole load at
    /// once.
    Syringe,
    /// Injects its reagents at once, then is used up.
    Medipen,
}

/// A medicine item's kind and reagents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedicineDef {
    pub kind: MedicineKind,
    /// For bottles and syringes: the most they hold, in hundredths of a
    /// unit. Default 0.
    #[serde(default)]
    pub capacity: u32,
    /// What one holds when made (for a pill or medipen, always).
    #[serde(default)]
    pub contents: Vec<(Reagent, u32)>,
    /// Ticks it takes to give someone else (on yourself, longer:
    /// `medical.ron`'s `self_treat_permille`). Default 0: at once.
    #[serde(default)]
    pub ticks: u16,
}

impl MedicineDef {
    /// What one holds when made.
    pub fn made_with(&self) -> Reagents {
        Reagents::of(&self.contents)
    }

    /// Whether each one keeps its own reagents (bottles and syringes: they
    /// are filled and emptied), rather than always holding what it was
    /// made with.
    pub fn refillable(&self) -> bool {
        matches!(self.kind, MedicineKind::Bottle | MedicineKind::Syringe)
    }
}

impl Defs {
    /// Check the items' `medicine`: bottles and syringes don't stack, hold
    /// something and start with no more than they hold; pills and
    /// medipens hold something.
    pub(super) fn validate_medicine(&self) -> Result<(), String> {
        for item in &self.items {
            let Some(m) = &item.medicine else {
                continue;
            };
            let made = m.made_with().total();
            let fault = if m.refillable() {
                (item.max_stack != 1 || m.capacity == 0 || made > m.capacity)
                    .then_some("needs max_stack 1, a capacity, and no more contents than it")
            } else {
                (made == 0).then_some("needs contents")
            };
            if let Some(fault) = fault {
                return Err(format!("items.ron: {} ({:?}) {fault}", item.name, m.kind));
            }
        }
        Ok(())
    }
}
