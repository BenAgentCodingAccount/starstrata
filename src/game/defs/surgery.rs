//! Surgery's numbers (`surgery.ron`, `docs/design/medical.md` decision
//! 17): which items do which steps and how well, how a surface changes
//! the odds, and what a failed step costs.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::{OrganKind, SurgeryStep};
use crate::game::world::TileKind;

/// An item that does surgery steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurgeryToolDef {
    /// The item's id in `items.ron`.
    pub item: u16,
    /// The steps it does.
    pub steps: Vec<SurgeryStep>,
    /// Its chance of success on an operating table, in percent (a
    /// stand-in tool's is lower).
    pub chance: u32,
}

/// Everything about surgery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurgeryDef {
    pub tools: Vec<SurgeryToolDef>,
    /// The surfaces a patient can lie on and their chance, in percent;
    /// anywhere else is `floor_chance`.
    pub surfaces: Vec<(TileKind, u32)>,
    pub floor_chance: u32,
    /// Brute on the organ's part from a failed step, in hundredths.
    pub fail_brute: u32,
    /// The ticks a step takes the crew who operate unasked.
    pub step_ticks: u16,
    /// From this much damage to an organ, in thousandths of what it takes,
    /// the crew operate on it; from the second, they give medicine for it.
    pub operate_from: u32,
    pub medicine_from: u32,
    /// The Medicine it takes to do an operation somebody ordered.
    pub order_level: u8,
    /// The organs behind bone: reaching them needs a saw.
    pub behind_bone: Vec<OrganKind>,
}

impl SurgeryDef {
    /// The tool def of item kind `item`, if it does surgery.
    pub fn tool(&self, item: u16) -> Option<&SurgeryToolDef> {
        self.tools.iter().find(|t| t.item == item)
    }

    /// The chance, in percent, on the tile kind `surface`.
    pub fn surface_chance(&self, surface: Option<TileKind>) -> u32 {
        surface
            .and_then(|s| self.surfaces.iter().find(|(k, _)| *k == s))
            .map_or(self.floor_chance, |(_, c)| *c)
    }
}

impl Defs {
    /// Check `surgery.ron`: tools name known items, chances are percents,
    /// and every step but putting in an organ has a tool.
    pub(super) fn validate_surgery(&self) -> Result<(), String> {
        let s = &self.surgery;
        for tool in &s.tools {
            if self.item(tool.item).is_none() || tool.chance == 0 || tool.chance > 100 {
                return Err(format!(
                    "surgery.ron: tool {} must be a known item with a chance of 1 to 100",
                    tool.item
                ));
            }
        }
        let chances = s.surfaces.iter().map(|(_, c)| *c).chain([s.floor_chance]);
        if chances.into_iter().any(|c| c == 0 || c > 100) {
            return Err("surgery.ron: surface chances are 1 to 100".to_string());
        }
        for step in SurgeryStep::ALL {
            let needs_tool = step != SurgeryStep::Implant;
            if needs_tool && !s.tools.iter().any(|t| t.steps.contains(&step)) {
                return Err(format!("surgery.ron: no tool does {step:?}"));
            }
        }
        Ok(())
    }
}
