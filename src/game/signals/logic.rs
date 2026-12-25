//! Logic boxes: two numbers in, one out. The first comes off a wire behind
//! the box, the second off another there or from its own setting, and what
//! it makes of them goes onto a wire ahead.

use super::{wire_of, Device, Op, Way, Wired};
use crate::game::grid::Grid;
use crate::game::level::Level;

/// The numbers the box at `device` takes in, 0 off no wire.
pub fn numbers(grid: &Grid, level: &Level, z: i16, at: (u16, u16), its: &Wired) -> (i32, i32) {
    let kind = crate::game::world::TileKind::LogicBox;
    let wire = |layer| {
        let wire = wire_of(&level.tile_map, at, (kind, Way::In), layer);
        wire.and_then(|(layer, on)| grid.signals.on(z, on, layer))
            .unwrap_or(0)
    };
    let second = match its.second {
        Some(layer) => wire(Some(layer)),
        None => its.number,
    };
    (wire(its.reads), second)
}

/// What the box at `device`, set as `its`, sends.
pub(super) fn work(grid: &Grid, level: &Level, device: &Device, its: &mut Wired) -> i32 {
    let (a, b) = numbers(grid, level, device.z, device.at, its);
    if let Some(sum) = its.op.sum(a, b) {
        its.memory = 0;
        return sum;
    }
    let yes = match its.op {
        Op::Both => a != 0 && b != 0,
        Op::Either => a != 0 || b != 0,
        Op::Hold => {
            let on = b == 0 && (a != 0 || its.memory != 0);
            its.memory = i32::from(on);
            on
        }
        Op::Wait => {
            // It counts no further than it needs to.
            its.memory = match a {
                0 => 0,
                _ => (its.memory + 1).min(b.max(1)),
            };
            a != 0 && its.memory >= b
        }
        op => op.holds(a, b),
    };
    if !matches!(its.op, Op::Hold | Op::Wait) {
        its.memory = 0;
    }
    if yes {
        its.gives()
    } else {
        0
    }
}
