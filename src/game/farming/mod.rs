//! Crops in hydroponics trays (`docs/design/farming.md`).
//!
//! The player says what a tray is to grow ([`Tray::sow`]). Someone plants
//! it, sees to it now and then, and picks what is ripe ([`chore`],
//! [`work`]); in between, every few ticks, the plant drinks, breathes and
//! grows ([`growth`]), as well as it is.
//!
//! What goes wrong is a [`Strain`]: neglect so far (dry, untended, left to
//! rot) and a bad place (dark, cold, hot, airless). Each has its cost in
//! `crops.ron`; a sickness that spreads would be one more. Under any, a
//! plant loses health; under none it mends. How healthy it is sets how fast
//! it grows and how much it gives; with none left it is dead, and is
//! cleared out by whoever sees to the tray.

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::defs::{CropDef, CropsDef, Defs};
use crate::game::grid::Grids;
use crate::game::level::Level;
use crate::game::orders::take_commands;
use crate::game::schedule::with_grids;
use crate::game::workplace::{faced, has_site};
use crate::game::world::{PlayerCommand, Position, TileKind, WorkingOn};

mod growth;
mod sow;
#[cfg(test)]
mod tests;
mod work;

pub(crate) use sow::grown;
pub use work::ready_trays;

/// The most health a plant has.
pub const FULL_HEALTH: u16 = 1000;

/// Something that is bad for a plant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Strain {
    /// No water in the tray.
    Dry,
    /// Nobody has seen to it for too long.
    Untended,
    /// The tray's lamp has no power.
    Dark,
    Cold,
    Hot,
    /// Too little air to live in.
    NoAir,
    /// Ripe, and never picked.
    Rotting,
}

/// What grows in a tray.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plant {
    /// Its kind, in `crops.ron`.
    pub crop: u16,
    /// How long it has grown, in hundredths of a second at full health.
    pub grown: u32,
    /// Out of [`FULL_HEALTH`]; dead at 0.
    pub health: u16,
    /// Seconds since someone saw to it.
    pub untended: u32,
    /// Seconds since it was ripe.
    pub ripe_for: u32,
    /// What is bad for it now.
    pub strains: Vec<Strain>,
}

/// A tray.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Tray {
    /// What to plant in it; `None` to leave it empty.
    pub sow: Option<u16>,
    pub plant: Option<Plant>,
    /// The water in it, in millilitres.
    pub water: u32,
    /// Work done on what is to be done now, in percent of a plain tick,
    /// summed.
    pub done: u32,
}

/// The trays of a level that are to grow anything or do, by `(x, y)`.
pub type Trays = BTreeMap<(u16, u16), Tray>;

/// Something to do at a tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chore {
    /// Pick what is ripe.
    Harvest,
    /// Clear out what died.
    Clear,
    Plant,
    /// Weed, prune and feed it.
    Tend,
}

/// How far a plant is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Growth {
    Sprout,
    Young,
    Ripe,
    Dead,
}

impl Plant {
    /// A new one of the kind `crop`.
    pub fn new(crop: u16) -> Self {
        Self {
            crop,
            grown: 0,
            health: FULL_HEALTH,
            untended: 0,
            ripe_for: 0,
            strains: Vec::new(),
        }
    }

    /// How far it has grown, in thousandths of ripe.
    pub fn permille(&self, crop: &CropDef) -> u32 {
        let whole = u64::from(crop.grow_s) * 100;
        (u64::from(self.grown) * 1000 / whole.max(1)).min(1000) as u32
    }

    pub fn growth(&self, crop: &CropDef) -> Growth {
        match self.permille(crop) {
            _ if self.health == 0 => Growth::Dead,
            1000 => Growth::Ripe,
            n if n >= 300 => Growth::Young,
            _ => Growth::Sprout,
        }
    }

    /// How many it gives now: fewer the worse it is, at least one.
    pub fn gives(&self, crop: &CropDef) -> u16 {
        let whole = u32::from(crop.gives) * u32::from(self.health);
        let n = (whole + u32::from(FULL_HEALTH) / 2) / u32::from(FULL_HEALTH);
        (n as u16).max(1)
    }
}

/// What there is to do at `tray`, the most pressing.
pub fn chore(def: &CropsDef, tray: &Tray) -> Option<Chore> {
    let Some(plant) = &tray.plant else {
        return tray.sow.and_then(|c| def.crop(c)).map(|_| Chore::Plant);
    };
    match def.crop(plant.crop).map(|c| plant.growth(c)) {
        None | Some(Growth::Dead) => Some(Chore::Clear),
        Some(Growth::Ripe) => Some(Chore::Harvest),
        _ => (plant.untended >= def.tray.tend_from_s).then_some(Chore::Tend),
    }
}

/// The tray at `at` of `level`, if it has anything to do with crops yet.
pub fn tray(level: &Level, at: (u16, u16)) -> Option<&Tray> {
    let is_one = level.tile_map.tile(at.0, at.1) == Some(TileKind::Hydroponics);
    level.trays.get(&at).filter(|_| is_one)
}

/// What there is to do at the tray at `at`, if it is one.
pub fn chore_at(defs: &Defs, grids: &Grids, at: Position) -> Option<Chore> {
    let level = crate::game::workplace::level_of(grids, at)?;
    chore(&defs.crops, tray(level, at.xy())?)
}

/// `who` sees to the tray they face. Whether there was anything to do.
pub fn tend(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(at) = faced(world, grids, who, TileKind::Hydroponics) else {
        return false;
    };
    let ready = chore_at(world.resource(), grids, at).is_some() && !has_site(world, at);
    if ready {
        world.entity_mut(who).insert(WorkingOn(at));
    }
    ready
}

/// Carries out [`PlayerCommand::Farm`]. Runs with the other uses of what is
/// ahead, before anyone's work.
pub fn tend_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Farm));
    for order in orders {
        with_grids(world, |world, grids| tend(world, grids, order.actor));
    }
}

/// A tick of every tray: what is worked at gets on, and on their ticks the
/// plants grow. Runs after power and the pipes' machines.
pub fn farming_system(world: &mut World) {
    with_grids(world, |world, grids| {
        work::work_all(world, grids);
        growth::grow_all(world, grids);
    });
}

/// What grows in the tray at `at` of `level`, for those who look at it.
pub fn label(defs: &Defs, level: &Level, at: (u16, u16)) -> Option<String> {
    if level.tile_map.tile(at.0, at.1) != Some(TileKind::Hydroponics) {
        return None;
    }
    let crops = &defs.crops;
    let its = tray(level, at);
    let grows = its.and_then(|t| t.plant.as_ref());
    let Some((plant, crop)) = grows.and_then(|p| Some((p, crops.crop(p.crop)?))) else {
        let sow = its.and_then(|t| crops.crop(t.sow?));
        return Some(match sow {
            Some(crop) => format!("To be planted: {}", crop.name),
            None => "Nothing planted".to_string(),
        });
    };
    Some(match plant.growth(crop) {
        Growth::Dead => format!("{}: dead", crop.name),
        Growth::Ripe => format!("{}: ripe", crop.name),
        _ => format!("{}: {}% grown", crop.name, plant.permille(crop) / 10),
    })
}
