//! Reagent definitions (`reagents.ron`): what each reagent does in a
//! bloodstream, and how fast it is used up (`docs/design/medical.md`,
//! decision 11). Amounts are in hundredths of a unit, damage in
//! hundredths of a point, both per tick.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::{DamageKind, OrganKind, Reagent};

/// One reagent's effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReagentDef {
    pub reagent: Reagent,
    /// Shown in menus and on labels.
    pub name: String,
    /// Used up each tick.
    pub metabolism: u32,
    /// More than this in the blood is an overdose; 0: it never is.
    #[serde(default)]
    pub overdose: u32,
    /// Damage healed each tick: brute and burn on the worst part.
    #[serde(default)]
    pub heal: Vec<(DamageKind, u32)>,
    /// Organ damage mended each tick.
    #[serde(default)]
    pub organs: Vec<(OrganKind, u32)>,
    /// Blood made each tick.
    #[serde(default)]
    pub blood: u32,
    /// How much every bleed slows each tick.
    #[serde(default)]
    pub clot: u32,
    /// How much of every other reagent it clears each tick.
    #[serde(default)]
    pub purge: u32,
    /// A critical body stops getting worse.
    #[serde(default)]
    pub stabilise: bool,
    /// A failed heart stops starving the body of air.
    #[serde(default)]
    pub heart_support: bool,
    /// Damage each tick while overdosed: brute and burn spread over the
    /// body.
    #[serde(default)]
    pub overdose_harm: Vec<(DamageKind, u32)>,
    /// The colour it is known by, `(r, g, b)`: viewports tint the labels
    /// of its bottles, pill bottles and medipens with it. Only drawing
    /// uses it. Default a plain light grey.
    #[serde(default = "plain_label")]
    pub color: (u8, u8, u8),
}

/// The label colour of a reagent that names none.
fn plain_label() -> (u8, u8, u8) {
    (200, 200, 200)
}

impl Defs {
    /// The definition of `reagent`.
    pub fn reagent(&self, reagent: Reagent) -> &ReagentDef {
        &self.reagents[reagent.index()]
    }

    /// Check `reagents.ron`: every reagent once, in [`Reagent::ALL`]
    /// order, each used up at some rate.
    pub(super) fn validate_reagents(&self) -> Result<(), String> {
        let order: Vec<Reagent> = self.reagents.iter().map(|d| d.reagent).collect();
        if order != Reagent::ALL {
            return Err(format!(
                "reagents.ron: list every reagent once, in order: {:?}",
                Reagent::ALL
            ));
        }
        if let Some(d) = self.reagents.iter().find(|d| d.metabolism == 0) {
            return Err(format!(
                "reagents.ron: {:?} needs a metabolism above 0",
                d.reagent
            ));
        }
        Ok(())
    }
}
