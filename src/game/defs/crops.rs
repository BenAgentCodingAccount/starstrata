//! What grows in hydroponics trays, and what it needs (`crops.ron`,
//! `crate::game::farming`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::farming::{Chore, Strain};

/// One crop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropDef {
    /// Used in saves; never reuse one.
    pub id: u16,
    pub name: String,
    /// What is picked: an item kind, and how many from a healthy plant.
    pub item: u16,
    pub gives: u16,
    /// Seconds from planted to ripe, in good health.
    pub grow_s: u32,
    /// Its pictures' key: `_young` and `_ripe` are added.
    pub sprite: String,
}

/// What every tray and plant goes by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayDef {
    /// Seconds between two steps of growing.
    pub step_s: u32,
    /// The water a tray holds, and a plant drinks each step, in millilitres.
    pub holds_ml: u32,
    pub drinks_ml: u32,
    /// Seconds after which a plant wants seeing to, and after which it
    /// ails for want of it.
    pub tend_from_s: u32,
    pub neglected_s: u32,
    /// Seconds a ripe plant keeps before it rots.
    pub rots_s: u32,
    /// The least air pressure it lives in, in pascals.
    pub least_pa: u64,
    /// Too cold below, too hot above, in hundredths of a kelvin.
    pub cold_ck: u32,
    pub hot_ck: u32,
    /// Carbon dioxide it turns into oxygen each step.
    pub breathes: u32,
    /// Health it gains each step with nothing wrong, of 1000.
    pub mends: u32,
    /// Ticks each chore takes someone working at a plain pace.
    pub plant_ticks: u32,
    pub tend_ticks: u32,
    pub harvest_ticks: u32,
    pub clear_ticks: u32,
}

/// `crops.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropsDef {
    pub tray: TrayDef,
    /// The health each thing wrong costs a step, of 1000; what is not
    /// listed costs none.
    pub strains: BTreeMap<Strain, u32>,
    pub crops: Vec<CropDef>,
}

impl CropsDef {
    pub fn crop(&self, id: u16) -> Option<&CropDef> {
        self.crops.iter().find(|c| c.id == id)
    }

    /// The health `strain` costs a step.
    pub fn cost(&self, strain: Strain) -> u32 {
        self.strains.get(&strain).copied().unwrap_or(0)
    }

    /// How long `chore` takes.
    pub fn ticks(&self, chore: Chore) -> u32 {
        match chore {
            Chore::Plant => self.tray.plant_ticks,
            Chore::Tend => self.tray.tend_ticks,
            Chore::Harvest => self.tray.harvest_ticks,
            Chore::Clear => self.tray.clear_ticks,
        }
    }
}

impl Defs {
    /// Check `crops.ron`: each crop once, of a known item, taking some time
    /// and giving something.
    pub(super) fn validate_crops(&self) -> Result<(), String> {
        let def = &self.crops;
        if def.tray.step_s == 0 || def.tray.neglected_s < def.tray.tend_from_s {
            return Err("crops.ron: a tray's times are wrong".to_string());
        }
        for crop in &def.crops {
            let once = def.crops.iter().filter(|c| c.id == crop.id).count() == 1;
            let real = self.item(crop.item).is_some();
            if !once || !real || crop.gives == 0 || crop.grow_s == 0 {
                return Err(format!("crops.ron: {} is wrong", crop.name));
            }
        }
        Ok(())
    }
}
