//! Sectors: separate parts of space, each with its own world coordinates.
//!
//! Every [`Grid`] is in one sector ([`Grid::sector`]), and only grids of the
//! same sector have anything to do with each other: they collide, dock, are
//! seen, are shot at and are mined together. Two grids of different sectors
//! may have overlapping transforms; that means nothing. Whatever compares
//! places in world space must go through [`Grids::in_sector`] (or compare
//! sectors), never [`Grids::iter`]. A dock tree is always in one sector.
//!
//! **Every sector ticks in full, all the time.** The tick systems walk every
//! grid whatever its sector, and nothing in the simulation knows which sector
//! is being looked at: the view never changes what happens. (A tick of the
//! demo with its belt takes well under a millisecond, `examples/bench_tick.rs`,
//! so there is nothing to save by slowing the far ones down.)
//!
//! A sector is the space at one site of the system map ([`sites`]; the sun,
//! planets and moons they are by: [`bodies`]), made
//! from the site's seed when a ship first arrives ([`places`]: asteroids by
//! [`belt`], hulls by [`hulks`]). A ship goes from one to another by
//! [`transit`], and is in a sector of its own on the way ([`trip`]). New sites turn up as the game goes on (`turn_up.rs`). The numbers are in `sectors.ron`.

use serde::{Deserialize, Serialize};

use crate::game::grid::{Grid, GridId, Grids};

pub mod belt;
pub mod bodies;
mod gap;
mod generate;
pub mod hulks;
mod places;
pub mod sites;
mod spent;
pub mod transit;
pub mod trip;
mod turn_up;

pub use bodies::{Body, BodyId, BodyKind};
pub(crate) use gap::nearby;
pub(crate) use hulks::fit_out;
pub(crate) use places::{loot as pick_loot, make as make_place};
pub use sites::{apart, scan_steps, size_in_words};
pub use sites::{IntelLevel, SectorMap, SectorSite, SiteKind, SiteSignature, SCANNED};
pub use spent::spent_system;
pub use transit::{
    drive_fuel, drive_tank, transit_check, transit_system, Drive, NO_ENGINE, UNDER_WAY,
};
pub use turn_up::turn_up_system;

/// Which sector a grid is in: the index of its site in the [`SectorMap`], or
/// that of a ship under way ([`trip`]).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct SectorId(pub u16);

impl SectorId {
    /// Where a game starts: the station, the outpost and the derelict.
    pub const HOME: SectorId = SectorId(0);
    /// The asteroid field every game has.
    pub const ASTEROID_BELT: SectorId = SectorId(1);
}

impl Grids {
    /// The grids in `sector`, in id order.
    pub fn in_sector(&self, sector: SectorId) -> impl Iterator<Item = &Grid> {
        self.iter().filter(move |g| g.sector == sector)
    }

    /// The sector of grid `id`; the home sector if there is no such grid.
    pub fn sector_of(&self, id: GridId) -> SectorId {
        self.get(id).map_or(SectorId::HOME, |g| g.sector)
    }
}

#[cfg(test)]
mod tests;
