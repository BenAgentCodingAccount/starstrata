//! What goes by the wire under it: a door opens, an airlock unseals and
//! anything with a switch comes on when its rule starts to hold, and the
//! other way round when it stops. Only then: between those changes hands
//! and crew use it as ever.

use bevy_ecs::world::World;

use super::{wire_of, Device, Way, Wired, SENDERS};
use crate::game::defs::Defs;
use crate::game::grid::Grid;
use crate::game::switching::turn;
use crate::game::world::{Heading, Position, TileKind, TileMap};

/// Whether what is at `at` can go by a wire under it: a door, an airlock,
/// what has a switch, or a wall light over it.
pub fn obeys(defs: &Defs, map: &TileMap, at: (u16, u16)) -> bool {
    let Some(kind) = map.tile(at.0, at.1) else {
        return false;
    };
    let switched = kind.is_switched() || defs.tile(kind).power_draw > 0;
    let moves = matches!(kind, TileKind::Door | TileKind::Airlock);
    !SENDERS.contains(&kind) && (switched || moves || lights(map, at).next().is_some())
}

/// The wall lights over `(x, y)`.
fn lights(map: &TileMap, (x, y): (u16, u16)) -> impl Iterator<Item = (u16, u16, Heading)> + '_ {
    let at = Heading::ALL.into_iter().map(move |wall| (x, y, wall));
    at.filter(|&at| map.fixture(at).is_some())
}

/// `device` goes by its wire: if its rule holds now and did not before, or
/// the other way round, it is switched. One that could not be (a door
/// somebody stands in) tries again.
pub(super) fn go_by(world: &mut World, grid: &mut Grid, device: &Device) {
    let (id, z, at) = (grid.id, device.z, device.at);
    let Some(level) = grid.levels.get(z) else {
        return;
    };
    let mut its = Wired::at(level, at);
    let wire = wire_of(&level.tile_map, at, (device.kind, Way::In), its.reads);
    let value = wire.and_then(|(layer, on)| grid.signals.on(z, on, layer));
    let holds = value.map(|v| its.op.holds(v, its.number));
    let now = holds.map_or(0, |holds| 1 + i32::from(holds));
    if now == its.memory {
        return;
    }
    let Some(level) = grid.levels.get_mut(z) else {
        return;
    };
    // The first look only sees how things are.
    if its.memory != 0 && now != 0 {
        let map = &mut level.tile_map;
        let on = now == 2;
        let place = Position {
            grid: id,
            x: at.0,
            y: at.1,
            z,
        };
        if !turn(world, map, place, on) {
            return;
        }
        for light in lights(map, at).collect::<Vec<_>>() {
            if let Some(mut lamp) = map.fixture(light).filter(|l| l.on != on) {
                lamp.on = on;
                let _ = map.set_fixture(light, Some(lamp));
            }
        }
    }
    its.memory = now;
    its.keep(level, at);
}
