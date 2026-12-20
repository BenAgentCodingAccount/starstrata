//! What hits leave behind for a while: bullet holes, scorches and blood.

use std::time::Duration;

use super::place::{light_at, lit};
use super::Placed;
use crate::game::world::TileKind;
use crate::game::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::render::snapshot::{Dab, RenderSnapshot};
use crate::render::sprite_registry::{Effect, SpriteRegistry};

/// How long a mark stays, fading over its last third.
pub(super) const MARK_TIME: Duration = Duration::from_secs(45);

/// A kind of mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// A bullet hole, gone when the tile is no longer this kind.
    Hole(TileKind),
    /// A burn, gone when the tile is no longer this kind.
    Scorch(TileKind),
    /// Blood on the floor.
    Blood,
}

impl Mark {
    /// Its picture, and the tile kind it is on if it goes with the tile.
    fn look(self) -> (Effect, Option<TileKind>) {
        match self {
            Mark::Hole(kind) => (Effect::BulletHole, Some(kind)),
            Mark::Scorch(kind) => (Effect::Scorch, Some(kind)),
            Mark::Blood => (Effect::Blood, None),
        }
    }
}

/// Draw `mark`, `age` old, on its layer, under the people and things there.
pub(super) fn push_mark(
    layer: &mut RenderSnapshot,
    mark: &Placed<Mark>,
    age: Duration,
    sprites: &SpriteRegistry,
) {
    let (effect, on) = mark.what.look();
    let i = usize::from(mark.tile.y) * layer.width as usize + usize::from(mark.tile.x);
    if on.is_some_and(|kind| layer.tiles.get(i) != Some(&kind)) {
        return;
    }
    let left = 1.0 - age.as_secs_f32() / MARK_TIME.as_secs_f32();
    let strength = (left * 3.0).clamp(0.0, 1.0);
    let dab = Dab {
        at: mark.at,
        size: (TILE, TILE),
        // By quarter turns, so its pixels stay square to the tiles.
        angle: mark.angle.wrapping_add(0x2000) & 0xC000,
        picture: Some(sprites.effect(effect)),
        color: (255, 255, 255, (255.0 * strength) as u8),
        glow: false,
    };
    let light = light_at(layer, mark.tile);
    layer.marks.push(lit(dab, light));
}
