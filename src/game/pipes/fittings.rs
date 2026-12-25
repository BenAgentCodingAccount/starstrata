//! What works on pipes: pumps and valves, each with a side behind it and
//! one ahead. A pump's side with no pipe or tank works on the room there.

use serde::{Deserialize, Serialize};

use super::nets::{NetOf, Node, PipeNet, TANK};
use super::Gases;
use crate::game::atmosphere::{holds_air, Atmosphere};
use crate::game::defs::{Defs, PipesDef};
use crate::game::level::{Level, Levels};
use crate::game::world::{Heading, SubfloorKind, TileKind, TileState};

/// How someone has set a pump, a valve or a tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fitting {
    /// The pipe layer it joins behind it, or a tank all round; `None` for
    /// the lowest there is.
    pub from: Option<u8>,
    /// The one it joins ahead.
    pub to: Option<u8>,
    /// What a pump fills to, in kilopascals.
    pub kpa: u32,
}

impl Fitting {
    /// As it is built.
    pub fn new(def: &PipesDef) -> Self {
        Self {
            from: None,
            to: None,
            kpa: def.pump_kpa,
        }
    }

    /// Whether it could be set so.
    pub fn is_valid(&self, def: &PipesDef) -> bool {
        let layers = self.from.into_iter().chain(self.to);
        self.kpa <= def.most_kpa && layers.into_iter().all(|l| super::LAYERS.contains(&l))
    }

    /// The fitting at `(x, y)` as it is set.
    pub fn at(level: &Level, def: &PipesDef, at: (u16, u16)) -> Self {
        level.fittings.get(&at).copied().unwrap_or(Self::new(def))
    }
}

/// What is on one side of a pump or valve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// This net, by the layer it is joined on ([`TANK`] for a tank).
    Net(usize, u8),
    /// The air of this tile.
    Room(u16, u16),
    /// Nothing: what goes there is gone.
    Space,
    /// A wall.
    Shut,
}

/// A pump or valve and what it stands between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Device {
    pub z: i16,
    pub at: (u16, u16),
    pub kind: TileKind,
    pub from: End,
    pub to: End,
}

/// What is at `at`, beside a fitting: a tank, the pipe of layer `chosen` or
/// else the lowest, or whatever air there is.
fn end(level: &Level, z: i16, net_of: &NetOf, at: Option<(u16, u16)>, chosen: Option<u8>) -> End {
    let map = &level.tile_map;
    let Some((x, y)) = at.filter(|&(x, y)| map.in_bounds(x, y)) else {
        return End::Space;
    };
    let net = |layer| {
        let net = net_of.get(&Node { z, y, x, layer })?;
        Some(End::Net(*net, layer))
    };
    let pipe = match chosen {
        Some(layer) => net(layer),
        None => super::LAYERS.into_iter().find_map(net),
    };
    if let Some(end) = net(TANK).or(pipe) {
        return end;
    }
    match map.tile(x, y) {
        Some(TileKind::Space) => End::Space,
        _ if holds_air(map, x, y) => End::Room(x, y),
        _ => End::Shut,
    }
}

/// Every pump and valve of a grid, by level, row and column.
pub(super) fn find(def: &PipesDef, levels: &Levels, net_of: &NetOf) -> Vec<Device> {
    let mut found = Vec::new();
    for (z, level) in levels.iter() {
        let map = &level.tile_map;
        let width = usize::from(map.width());
        for (idx, &kind) in map.cells().0.iter().enumerate() {
            if !matches!(kind, TileKind::GasPump | TileKind::PipeValve) {
                continue;
            }
            let at = ((idx % width) as u16, (idx / width) as u16);
            let set = Fitting::at(level, def, at);
            let faces = map.heading(at.0, at.1);
            let side = |to: Heading| to.step(at.0, at.1);
            found.push(Device {
                z,
                at,
                kind,
                from: end(level, z, net_of, side(faces.opposite()), set.from),
                to: end(level, z, net_of, side(faces), set.to),
            });
        }
    }
    found
}

/// The pressure at `end`.
pub(super) fn pressure_pa(def: &PipesDef, nets: &[PipeNet], air: &Atmosphere, end: End) -> u64 {
    match end {
        End::Net(net, _) => nets[net].pressure_pa(def),
        End::Room(x, y) => air.mix(x, y).pressure_pa(),
        End::Space | End::Shut => 0,
    }
}

/// A tile of a room, in thousandths of a tile.
const TILE: u64 = 1000;

/// `ticks` ticks of the pump `device`, set to fill to `kpa`.
fn pump(def: &PipesDef, nets: &mut [PipeNet], air: &mut Atmosphere, device: &Device, kpa: u32) {
    let ticks = crate::game::atmosphere::MIX_INTERVAL;
    let temperature = match device.from {
        End::Net(net, _) => nets[net].gas.temperature(),
        End::Room(x, y) => u64::from(air.mix(x, y).temperature),
        End::Space | End::Shut => return,
    };
    let volume = match device.to {
        End::Net(net, _) => nets[net].volume(def),
        End::Room(..) => TILE,
        End::Space => u64::MAX,
        End::Shut => return,
    };
    let most = u64::from(def.pump_per_tick) * ticks;
    let now = pressure_pa(def, nets, air, device.to);
    let short = (u64::from(kpa) * 1000).saturating_sub(now);
    let n = match device.to {
        End::Space => most,
        _ => Gases::amount_for(short, volume, temperature).min(most),
    };
    if n == 0 || device.from == device.to {
        return;
    }
    let gas = match device.from {
        End::Net(net, _) => nets[net].gas.take_amount(n),
        End::Room(x, y) => air.draw(x, y, n),
        End::Space | End::Shut => return,
    };
    match device.to {
        End::Net(net, _) => nets[net].gas.add(gas),
        End::Room(x, y) => air.pour(x, y, gas),
        End::Space | End::Shut => {}
    }
}

/// An open valve: half of what would even its two sides out goes over.
fn even_out(def: &PipesDef, nets: &mut [PipeNet], device: &Device) {
    let (End::Net(a, _), End::Net(b, _)) = (device.from, device.to) else {
        return;
    };
    let (pa, pb) = (nets[a].pressure_pa(def), nets[b].pressure_pa(def));
    let (from, to, over) = match pa >= pb {
        true => (a, b, pa - pb),
        false => (b, a, pb - pa),
    };
    if from == to {
        return;
    }
    let (vf, vt) = (nets[from].volume(def), nets[to].volume(def));
    let temperature = nets[from].gas.temperature();
    let n = Gases::amount_for(over, vf * vt / (vf + vt), temperature);
    let gas = nets[from].gas.take_amount(n.div_ceil(2));
    nets[to].gas.add(gas);
}

/// Whether the fitting at `at` works: a pump that is on and has power, a
/// valve that is open.
pub(super) fn works(level: &Level, at: (u16, u16), kind: TileKind) -> bool {
    match kind {
        TileKind::GasPump => level.power.powered.binary_search(&at).is_ok(),
        _ => level.tile_map.state(at.0, at.1) != Some(TileState::Machine { on: false }),
    }
}

/// A turn of every device of a grid.
pub(super) fn run(defs: &Defs, levels: &mut Levels, nets: &mut [PipeNet], devices: &[Device]) {
    let def = &defs.pipes;
    for device in devices {
        let Some(level) = levels.get_mut(device.z) else {
            continue;
        };
        if !works(level, device.at, device.kind) {
            continue;
        }
        match device.kind {
            TileKind::GasPump => {
                let kpa = Fitting::at(level, def, device.at).kpa;
                pump(def, nets, &mut level.atmos, device, kpa);
            }
            _ => even_out(def, nets, device),
        }
    }
}

/// The name of the pipe of `layer` in the defs.
pub fn pipe_name(defs: &Defs, layer: u8) -> &str {
    let mut kinds = SubfloorKind::ALL.into_iter();
    let kind = kinds.find(|k| k.pipe_layer() == Some(layer));
    kind.map_or("", |k| &defs.subfloor(k).name)
}
