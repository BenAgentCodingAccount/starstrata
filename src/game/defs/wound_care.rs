//! What a wound-care item does (`items.ron`'s `wound_care`): bruise packs,
//! sutures, ointment, burn mesh and gauze (`docs/design/medical.md`,
//! decision 13). Each use takes one of the stack.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::DamageKind;

/// A wound-care item's effect on one body part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WoundCareDef {
    /// Brute or burn healed on the part, in hundredths of a point.
    #[serde(default)]
    pub heal: Vec<(DamageKind, u32)>,
    /// Whether it closes the part's bleed.
    #[serde(default)]
    pub stops_bleeding: bool,
    /// Ticks it takes to put on someone else (on yourself, longer:
    /// `medical.ron`'s `self_treat_permille`).
    pub ticks: u16,
}

impl Defs {
    /// Check the items' `wound_care`: it heals brute or burn or stops a
    /// bleed.
    pub(super) fn validate_wound_care(&self) -> Result<(), String> {
        for item in &self.items {
            let Some(w) = &item.wound_care else { continue };
            let heals_parts = w.heal.iter().all(|(kind, _)| kind.on_parts());
            if !heals_parts || (w.heal.is_empty() && !w.stops_bleeding) {
                return Err(format!(
                    "items.ron: {}'s wound_care must heal brute or burn, or stop bleeding",
                    item.name
                ));
            }
        }
        Ok(())
    }
}

impl Defs {
    /// Check the items' `starts_with`: each names a known kind, at least
    /// one, that the container takes, and only bottles and syringes are
    /// filled.
    pub(super) fn validate_starts_with(&self) -> Result<(), String> {
        for item in &self.items {
            for start in &item.starts_with {
                let Some(inner) = self.item(start.item) else {
                    return Err(format!(
                        "items.ron: {} starts with unknown item {}",
                        item.name, start.item
                    ));
                };
                let takes = item.storage.as_ref().is_some_and(|s| {
                    s.allows.is_empty() || inner.tags.iter().any(|t| s.allows.contains(t))
                });
                let fills = inner.medicine.as_ref().is_some_and(|m| m.refillable());
                if start.count == 0 || !takes || (!start.fill.is_empty() && !fills) {
                    return Err(format!(
                        "items.ron: {} can't start with {} x{}",
                        item.name, inner.name, start.count
                    ));
                }
            }
        }
        Ok(())
    }
}
