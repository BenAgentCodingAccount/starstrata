//! A hydroponics tray as its window shows it.

use crate::game::defs::Defs;
use crate::game::engine::GameEngine;
use crate::game::farming::{self, Chore, Growth, Plant, Strain, FULL_HEALTH};
use crate::game::level::Level;
use crate::game::world::Position;

/// What grows in a tray.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlantView {
    pub name: String,
    pub growth: Growth,
    /// Of a thousand.
    pub grown: u32,
    pub health: u32,
    /// Seconds to go at this pace; `None` when it does not grow.
    pub ripe_in: Option<u32>,
    /// How many it would give now.
    pub gives: u16,
    pub strains: Vec<Strain>,
}

/// A tray.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    /// What is planted next: a crop's id and name.
    pub sow: Option<(u16, String)>,
    /// Every crop there is: id and name.
    pub crops: Vec<(u16, String)>,
    pub plant: Option<PlantView>,
    pub chore: Option<Chore>,
    /// Someone is possessed, who could see to it by hand.
    pub by_hand: bool,
    pub water: u32,
    pub holds: u32,
}

/// The tray at `at` of `level`.
pub(super) fn tray(defs: &Defs, level: &Level, at: (u16, u16), by_hand: bool) -> TrayView {
    let def = &defs.crops;
    let its = farming::tray(level, at).cloned().unwrap_or_default();
    let name = |id: u16| def.crop(id).map_or(String::new(), |c| c.name.clone());
    TrayView {
        sow: its.sow.map(|id| (id, name(id))),
        crops: def.crops.iter().map(|c| (c.id, c.name.clone())).collect(),
        chore: farming::chore(def, &its),
        by_hand,
        water: its.water,
        holds: def.tray.holds_ml,
        plant: its.plant.as_ref().and_then(|p| plant(defs, p)),
    }
}

fn plant(defs: &Defs, plant: &Plant) -> Option<PlantView> {
    let crop = defs.crops.crop(plant.crop)?;
    let stopped = |s: &Strain| !matches!(s, Strain::Untended | Strain::Rotting);
    let grows = plant.growth(crop) < Growth::Ripe && !plant.strains.iter().any(stopped);
    let left = (crop.grow_s * 100).saturating_sub(plant.grown);
    let pace = 50 + u32::from(plant.health) * 50 / u32::from(FULL_HEALTH);
    Some(PlantView {
        name: crop.name.clone(),
        growth: plant.growth(crop),
        grown: plant.permille(crop),
        health: plant.health.into(),
        ripe_in: grows.then_some(left / pace),
        gives: plant.gives(crop),
        strains: plant.strains.clone(),
    })
}

impl GameEngine {
    /// What there is to do at the player's tray at `at`, if it is one.
    pub fn farm_chore(&self, at: Position) -> Option<Chore> {
        self.grids().get(at.grid).filter(|g| g.owner.is_player())?;
        farming::chore_at(self.defs(), self.grids(), at)
    }
}
