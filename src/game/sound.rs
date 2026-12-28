//! Who hears what. Asked when a sound is made, never run each tick: it is
//! heard as far as it is loud (`sounds.ron`) × the listener's ears × how the
//! air carries it × what stands between. The last three are 100% for now,
//! each in a function of its own, so whatever changes one of them (better
//! ears, headsets, thin or cold air, walls, suppressors) is worked out in its
//! place and nobody who asks has to know.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
pub use crate::game::defs::Sound;
use crate::game::grid::Grids;
use crate::game::world::Position;

/// Whether `who` hears `sound` made at `from`.
pub fn hears(world: &World, grids: &Grids, sound: Sound, from: Position, who: Entity) -> bool {
    let Some(&at) = world.get::<Position>(who) else {
        return false;
    };
    if (at.grid, at.z) != (from.grid, from.z) {
        return false;
    }
    let tiles = u64::from(world.resource::<Defs>().sound_tiles(sound));
    let (dx, dy) = (
        u64::from(at.x.abs_diff(from.x)),
        u64::from(at.y.abs_diff(from.y)),
    );
    // Nothing makes a sound carry further yet, so far off is not looked into.
    if dx.max(dy) > tiles {
        return false;
    }
    let parts = [
        ears_pct(world, who),
        air_pct(grids, from),
        between_pct(grids, from, at),
    ];
    // In hundredths of a tile.
    let reach = parts
        .iter()
        .fold(tiles * 100, |reach, pct| reach * pct / 100);
    (dx * dx + dy * dy) * 100 * 100 <= reach * reach
}

/// How well `who` hears.
fn ears_pct(_world: &World, _who: Entity) -> u64 {
    100
}

/// How well the air round `from` carries a sound.
fn air_pct(_grids: &Grids, _from: Position) -> u64 {
    100
}

/// How much of a sound comes through what stands between two places.
fn between_pct(_grids: &Grids, _from: Position, _to: Position) -> u64 {
    100
}
