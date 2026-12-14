//! Tile damage from collisions: the hook speed-based damage will use.

use bevy_ecs::world::World;

use crate::game::collision::{TileImpact, TileImpacts};

/// Tile-damage system: takes this tick's [`TileImpacts`] (filled by flight
/// just before it) and hands each to [`apply_impact`]. Draining them here
/// means an impact never outlives its tick, so none is ever saved.
pub fn tile_damage_system(world: &mut World) {
    let Some(mut impacts) = world.get_resource_mut::<TileImpacts>() else {
        return;
    };
    let impacts = std::mem::take(&mut impacts.0);
    for impact in impacts {
        apply_impact(world, impact);
    }
}

/// What one impact does to its tile. Nothing yet: walls are
/// indestructible (`docs/design/grids.md`, *Collisions and damage*). Later
/// a tile's durability (a def) takes damage scaled by `impact.strength`.
fn apply_impact(_world: &mut World, _impact: TileImpact) {}
