//! What shots did in the last tick, for viewports to draw: the stretch each
//! one flew and what it ran into. A fast shot can be fired and land within
//! one tick, so the [`super::Projectile`]s left in flight do not tell.
//!
//! Never saved, hashed or read by the simulation.

use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::path::Point;
use super::weapon::Weapon;
use crate::game::sector::SectorId;
use crate::game::world::Position;

/// The last tick's [`ShotTrace`]s, in the order the shots flew.
#[derive(Resource, Debug, Default)]
pub struct ShotTraces(pub Vec<ShotTrace>);

/// One shot's last tick, in world space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShotTrace {
    /// What fired it.
    pub weapon: Weapon,
    /// The sector it is in.
    pub sector: SectorId,
    /// The world level it is on.
    pub level: i16,
    /// Where it was as the tick began.
    pub from: Point,
    /// Where it got to.
    pub to: Point,
    /// How far into the tick it got there, 0 to 65536 (less than the whole
    /// tick when something stopped it).
    pub until: u32,
    /// The motion it shares with the grid it was fired from, over a whole
    /// tick.
    pub drift: Point,
    /// The tile it was fired from, when that was this tick.
    pub fired: Option<Position>,
    /// What ended it, if anything did.
    pub end: Option<ShotEnd>,
}

/// How a shot ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotEnd {
    /// Its range ran out.
    Spent,
    /// It hit someone standing (or lying) here.
    Person(Position),
    /// It hit someone adrift, on no tile.
    Adrift,
    /// It hit this tile, or an object on it.
    Tile(Position),
}

/// Forget the last tick's shots.
pub(super) fn clear(world: &mut World) {
    if let Some(mut traces) = world.get_resource_mut::<ShotTraces>() {
        traces.0.clear();
    }
}

/// Keep `trace` of a shot this tick. One just fired flies among grids that
/// have moved already: it is put back to where the grid it came from was,
/// so that it is drawn leaving the gun as the grid moves.
pub(in crate::game) fn keep(world: &mut World, mut trace: ShotTrace) {
    if trace.fired.is_some() {
        let left = 65536 - i64::from(trace.until);
        let (x, y) = trace.drift;
        trace.from = (trace.from.0 - x, trace.from.1 - y);
        trace.to = (trace.to.0 - x * left / 65536, trace.to.1 - y * left / 65536);
    }
    if !world.contains_resource::<ShotTraces>() {
        world.insert_resource(ShotTraces::default());
    }
    world.resource_mut::<ShotTraces>().0.push(trace);
}
