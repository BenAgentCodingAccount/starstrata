//! What a ship has mined: its count for the trip, and the lots that came in
//! just now, for viewports to show.

use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::schedule::TickCount;
use crate::game::world::Position;

/// How much of each ore a ship has mined since it last undocked, the kind
/// mined last first ([`crate::game::grid::Grid::mined`]). Saved.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Trip(pub Vec<(u16, u32)>);

impl Trip {
    /// `count` more of `ore`.
    pub(super) fn add(&mut self, ore: u16, count: u16) {
        let kept = self.0.iter().position(|&(o, _)| o == ore);
        let had = kept.map_or(0, |i| self.0.remove(i).1);
        self.0.insert(0, (ore, had + u32::from(count)));
    }
}

/// How many ticks a lot is remembered.
pub const LOT_SHOWS: u64 = 25;

/// The lots that came in within the last [`LOT_SHOWS`] ticks, oldest first.
/// Never saved, hashed or read by the simulation.
#[derive(Resource, Debug, Default)]
pub struct RecentLots(pub Vec<Lot>);

/// Ore out of one tile of rock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    /// The module that drilled it.
    pub module: Position,
    pub ore: u16,
    pub count: u16,
    /// The tick it came in.
    pub tick: u64,
}

pub(super) fn note(world: &mut World, module: Position, ore: u16, count: u16) {
    let tick = world.resource::<TickCount>().0;
    let mut lots = world.get_resource_or_insert_with(RecentLots::default);
    lots.0.push(Lot {
        module,
        ore,
        count,
        tick,
    });
}

/// Forget the lots that have been shown.
pub(super) fn forget_old(world: &mut World) {
    let now = world.resource::<TickCount>().0;
    if let Some(mut lots) = world.get_resource_mut::<RecentLots>() {
        lots.0.retain(|l| now < l.tick + LOT_SHOWS);
    }
}
