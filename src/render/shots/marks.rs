//! What hits leave behind for a while: bullet holes and blood.

use std::time::Duration;

use super::burst::mix;
use super::look::PX;
use super::place::{light_at, lit};
use super::Placed;
use crate::game::world::TileKind;
use crate::render::snapshot::{Color, Dab, RenderSnapshot};

/// How long a mark stays, fading over its last third.
pub(super) const MARK_TIME: Duration = Duration::from_secs(45);

/// A kind of mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// A bullet hole, gone when the tile is no longer this kind.
    Hole(TileKind),
    /// Blood on the floor.
    Blood,
}

/// Draw `mark`, `age` old, on its layer, under the people and things there.
pub(super) fn push_mark(layer: &mut RenderSnapshot, mark: &Placed<Mark>, age: Duration) {
    let left = 1.0 - age.as_secs_f32() / MARK_TIME.as_secs_f32();
    let strength = (left * 3.0).clamp(0.0, 1.0);
    let light = light_at(layer, mark.tile);
    let spot = |dx: i64, dy: i64, size: i64, (r, g, b, a): Color| {
        let dab = Dab {
            at: (mark.at.0 + dx, mark.at.1 + dy),
            size: (size, size),
            angle: 0,
            color: (r, g, b, (f32::from(a) * strength) as u8),
            glow: false,
        };
        lit(dab, light)
    };
    match mark.what {
        Mark::Hole(kind) => {
            let i = usize::from(mark.tile.y) * layer.width as usize + usize::from(mark.tile.x);
            if layer.tiles.get(i) == Some(&kind) {
                layer.marks.push(spot(0, 0, 3 * PX, (120, 118, 112, 200)));
                layer.marks.push(spot(0, 0, 2 * PX, (14, 13, 14, 255)));
            }
        }
        Mark::Blood => {
            for n in 0..9 {
                let roll = mix(mark.seed, n);
                let off = |bits: u32| (i64::from(bits & 0xFF) - 128) * 6 * PX / 128;
                let size = PX * (1 + i64::from((roll >> 16) % 3));
                let color = (112, 8, 12, 190);
                layer
                    .marks
                    .push(spot(off(roll), off(roll >> 8), size, color));
            }
        }
    }
}
