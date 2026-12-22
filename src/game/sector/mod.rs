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
//! A ship goes from one to another by [`transit`]; the asteroids of the belt
//! are made by [`belt`]. The sectors themselves are in `sectors.ron`.

use serde::{Deserialize, Serialize};

use crate::game::grid::{Grid, GridId, Grids};

pub mod belt;
mod gap;
pub mod transit;

pub use transit::{transit_check, transit_system};

/// Which sector a grid is in: an index into `sectors.ron`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct SectorId(pub u16);

impl SectorId {
    /// Where a game starts: the station, the outpost and the derelict.
    pub const HOME: SectorId = SectorId(0);
    /// The asteroid belt.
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
