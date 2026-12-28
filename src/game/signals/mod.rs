//! Signal wires (see `docs/design/signals.md`): each run of a layer of wire
//! carries one whole number, the sum of what is sent onto it. Buttons,
//! switches and sensors send; doors, airlocks, lights and machines with a
//! wire under them go by it ([`obey`]).
//!
//! What is sent in a tick is on the wires in the next, so the order things
//! are worked in never matters.

mod logic;
mod obey;
mod orders;
mod sense;
mod wired;

pub use logic::numbers;
pub use obey::obeys;
pub use orders::SetWired;
pub use sense::Sense;
pub use wired::{Op, Wired};

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::{Grid, GridId, Grids};
use crate::game::laid_nets::{beside, run_on, Family, NetOf, Node};
use crate::game::level::Level;
use crate::game::schedule::with_grids;
use crate::game::world::{Position, SubfloorKind, TileKind, TileMap, TileState};

/// The signal wires, by layer.
const WIRES: Family = Family {
    layer: SubfloorKind::signal_layer,
    layers: (1, LAYERS),
    own: &[],
};

/// How many layers of signal wire there are, counted from 1.
pub const LAYERS: u8 = 3;

/// What sends onto wires, set in its own window.
pub const SENDERS: [TileKind; 4] = [
    TileKind::SignalButton,
    TileKind::SignalSwitch,
    TileKind::SignalSensor,
    TileKind::LogicBox,
];

/// A tile that sends onto wires or goes by them, and the tile whose wires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Device {
    z: i16,
    at: (u16, u16),
    kind: TileKind,
}

/// A grid's signal wires and what is on them, all found again from the
/// tiles and each level's `wired`.
#[derive(Debug, Clone, Default)]
pub struct Signals {
    net_of: NetOf,
    /// What each net carries.
    values: Vec<i32>,
    devices: Vec<Device>,
    /// The tiles it was found on: each level's `built_generation`.
    seen: Vec<u64>,
    there: Vec<(Node, bool)>,
}

impl Signals {
    /// The number of the net of the wire of `layer` at `(x, y, z)`.
    fn net(&self, z: i16, (x, y): (u16, u16), layer: u8) -> Option<usize> {
        self.net_of.get(&Node { z, y, x, layer }).copied()
    }

    /// What the wire of `layer` at `(x, y, z)` carries.
    pub fn on(&self, z: i16, at: (u16, u16), layer: u8) -> Option<i32> {
        self.values.get(self.net(z, at, layer)?).copied()
    }
}

/// Which way numbers go between a thing and its wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    In,
    Out,
}

/// The tiles whose wires what stands on `at` can use, best first: its own,
/// then, for what sends, those beside it, and, for what hangs outside, the
/// wall it hangs on. A logic box takes numbers in from the tile behind it
/// and sends them out ahead.
fn reach(map: &TileMap, at: (u16, u16), kind: TileKind, way: Way) -> Vec<(u16, u16)> {
    let mut tiles = vec![at];
    if kind == TileKind::LogicBox {
        let ahead = map.heading(at.0, at.1);
        let side = match way {
            Way::In => ahead.opposite(),
            Way::Out => ahead,
        };
        return side.step(at.0, at.1).into_iter().collect();
    }
    if SENDERS.contains(&kind) {
        tiles.extend(beside(at));
    } else if kind == TileKind::LaserTurret {
        tiles.extend(map.heading(at.0, at.1).opposite().step(at.0, at.1));
    }
    tiles
}

/// The layers of wire what stands on `at` can use, each with a tile it is
/// on, by layer.
pub fn wires_for(map: &TileMap, at: (u16, u16), kind: TileKind, way: Way) -> Vec<(u8, (u16, u16))> {
    let tiles = reach(map, at, kind, way);
    let on = |layer| {
        let mut tiles = tiles.iter();
        tiles.find(|&&(x, y)| WIRES.on(map, x, y).any(|l| l == layer))
    };
    (1..=LAYERS)
        .filter_map(|layer| Some((layer, *on(layer)?)))
        .collect()
}

/// The wire what stands on `at` uses: the layer `chosen`, else the lowest
/// on the nearest tile that has any. 0 chooses none.
pub fn wire_of(
    map: &TileMap,
    at: (u16, u16),
    (kind, way): (TileKind, Way),
    chosen: Option<u8>,
) -> Option<(u8, (u16, u16))> {
    let wires = wires_for(map, at, kind, way);
    if let Some(chosen) = chosen {
        return wires.into_iter().find(|w| w.0 == chosen);
    }
    let tiles = reach(map, at, kind, way);
    let far = |on| tiles.iter().position(|&t| t == on);
    wires
        .into_iter()
        .min_by_key(|&(layer, on)| (far(on), layer))
}

/// Find the nets and what is on them again if the tiles of `grid` changed.
fn find_again(defs: &Defs, grid: &mut Grid) {
    let levels = || {
        grid.levels
            .iter()
            .map(|(_, l)| l.tile_map.built_generation())
    };
    if !grid.signals.seen.is_empty() && levels().eq(grid.signals.seen.iter().copied()) {
        return;
    }
    let seen = levels().collect();
    let there = WIRES.nodes(&grid.levels);
    if there != grid.signals.there {
        let joined = |node| run_on(&grid.levels, node);
        let (nets, net_of) = WIRES.nets(&grid.levels, &there, joined);
        grid.signals.net_of = net_of;
        grid.signals.values = vec![0; nets.len()];
        grid.signals.there = there;
    }
    let mut devices = Vec::new();
    for (z, level) in grid.levels.iter_mut() {
        let map = &level.tile_map;
        let here = devices.len();
        let width = usize::from(map.width());
        for (idx, (&kind, laid)) in map.cells().0.iter().zip(map.laid_cells()).enumerate() {
            let hung = kind == TileKind::LaserTurret;
            if laid.is_empty() && !hung && !SENDERS.contains(&kind) {
                continue;
            }
            let at = ((idx % width) as u16, (idx / width) as u16);
            let goes = obeys(defs, map, at) && !wires_for(map, at, kind, Way::In).is_empty();
            if goes || SENDERS.contains(&kind) {
                devices.push(Device { z, at, kind });
            }
        }
        let ours: std::collections::BTreeSet<_> = devices[here..].iter().map(|d| d.at).collect();
        level.wired.retain(|at, _| ours.contains(at));
    }
    grid.signals.devices = devices;
    grid.signals.seen = seen;
}

/// Put what was sent on the wires.
fn carry(grid: &mut Grid) {
    let signals = &mut grid.signals;
    signals.values.fill(0);
    for device in signals.devices.iter().filter(|d| SENDERS.contains(&d.kind)) {
        let Some(level) = grid.levels.get(device.z) else {
            continue;
        };
        let its = Wired::at(level, device.at);
        let map = &level.tile_map;
        let wire = wire_of(map, device.at, (device.kind, Way::Out), its.sends);
        let net = wire.and_then(|(layer, at)| signals.net(device.z, at, layer));
        if let Some(net) = net {
            signals.values[net] = signals.values[net].saturating_add(its.out);
        }
    }
}

/// The people of grid `id`, by where they stand.
fn people(world: &mut World, id: GridId) -> Vec<Position> {
    let mut query = world.query_filtered::<&Position, crate::game::people::AnyPerson>();
    // Only counted, so their order can't matter.
    query
        .iter(world)
        .filter(|p| p.grid == id)
        .copied()
        .collect()
}

/// Signals: puts what was sent last tick on the wires, then has everything
/// on them send or go by it. Runs before power, so what is switched off
/// draws none this tick.
pub fn signals_system(world: &mut World) {
    with_grids(world, |world, grids| {
        let ids: Vec<GridId> = grids.iter().map(|g| g.id).collect();
        for id in ids {
            run(world, grids, id);
        }
    });
}

fn run(world: &mut World, grids: &mut Grids, id: GridId) {
    let Some(grid) = grids.get_mut(id) else {
        return;
    };
    find_again(world.resource::<Defs>(), grid);
    if grid.signals.devices.is_empty() {
        return;
    }
    carry(grid);
    let sends = |d: &Device| SENDERS.contains(&d.kind);
    let near = match grid.signals.devices.iter().any(sends) {
        true => people(world, id),
        false => Vec::new(),
    };
    let devices = std::mem::take(&mut grid.signals.devices);
    for device in &devices {
        if sends(device) {
            send(world.resource::<Defs>(), grid, device, &near);
        } else {
            obey::go_by(world, grid, device);
        }
    }
    grid.signals.devices = devices;
}

/// What `device` sends this tick.
fn send(defs: &Defs, grid: &mut Grid, device: &Device, people: &[Position]) {
    let Some(level) = grid.levels.get(device.z) else {
        return;
    };
    let before = Wired::at(level, device.at);
    let mut its = before;
    its.out = match device.kind {
        TileKind::SignalButton => {
            its.memory = (its.memory - 1).max(0);
            if its.memory > 0 {
                its.gives()
            } else {
                0
            }
        }
        TileKind::SignalSwitch => {
            if is_on(&level.tile_map, device.at) {
                its.gives()
            } else {
                0
            }
        }
        TileKind::LogicBox => logic::work(grid, level, device, &mut its),
        _ => {
            let from = Position {
                grid: grid.id,
                x: device.at.0,
                y: device.at.1,
                z: device.z,
            };
            sense::read(defs, grid, level, from, (its.sense, people))
        }
    };
    if its != before {
        if let Some(level) = grid.levels.get_mut(device.z) {
            its.keep(level, device.at);
        }
    }
}

/// Whether the switch at `at` is on.
fn is_on(map: &TileMap, at: (u16, u16)) -> bool {
    map.state(at.0, at.1) == Some(TileState::Machine { on: true })
}

/// Press the button at `at`: it sends for a while from the next tick on.
pub(crate) fn press(defs: &Defs, level: &mut Level, at: (u16, u16)) {
    if level.tile_map.tile(at.0, at.1) == Some(TileKind::SignalButton) {
        let mut its = Wired::at(level, at);
        its.memory = 1 + defs.signals.button_ticks as i32;
        its.keep(level, at);
    }
}

#[cfg(test)]
mod tests;
