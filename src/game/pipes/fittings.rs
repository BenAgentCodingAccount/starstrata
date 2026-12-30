//! What works on pipes. Pumps, valves, filters and air supplies stand
//! between a side behind and one ahead; a side with no pipe or tank is the
//! room there. Vents and intakes stand between the room they are in and the
//! pipe under or beside them.

use serde::{Deserialize, Serialize};

use super::nets::{NetOf, Node, PipeNet, TANK};
use super::Gases;
use crate::game::atmosphere::{holds_air, Atmosphere, Gas, ROOM_TEMPERATURE};
use crate::game::defs::{Defs, MoverDef, PipesDef};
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
    /// What it fills to, in kilopascals.
    pub kpa: u32,
    /// The one gas it moves; `None` for all.
    pub gas: Option<Gas>,
}

impl Fitting {
    /// One of `kind` as it is built.
    pub fn new(def: &PipesDef, kind: TileKind) -> Self {
        let mover = def.mover(kind);
        Self {
            from: None,
            to: None,
            kpa: mover.map_or(0, |m| m.kpa),
            gas: mover.and_then(|m| m.gas),
        }
    }

    /// Whether it could be set so.
    pub fn is_valid(&self, def: &PipesDef) -> bool {
        let layers = self.from.into_iter().chain(self.to);
        self.kpa <= def.most_kpa && layers.into_iter().all(|l| super::LAYERS.contains(&l))
    }

    /// The fitting at `(x, y)` as it is set.
    pub fn at(level: &Level, def: &PipesDef, at: (u16, u16)) -> Self {
        let kind = level.tile_map.tile(at.0, at.1).unwrap_or(TileKind::Floor);
        let set = level.fittings.get(&at).copied();
        set.unwrap_or(Self::new(def, kind))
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

/// The pipe layer someone chose for a side of a fitting, and the one it
/// joins if none is chosen and there is one.
#[derive(Clone, Copy)]
struct Wants {
    chosen: Option<u8>,
    likes: Option<u8>,
}

/// The net a fitting joins at `(x, y)`: a tank, else the pipe it `wants`,
/// else the lowest if none is chosen.
fn net_at(z: i16, net_of: &NetOf, (x, y): (u16, u16), wants: Wants) -> Option<End> {
    let net = |layer| {
        let net = net_of.get(&Node { z, y, x, layer })?;
        Some(End::Net(*net, layer))
    };
    net(TANK).or_else(|| match wants.chosen {
        Some(layer) => net(layer),
        None => wants.likes.into_iter().chain(super::LAYERS).find_map(net),
    })
}

/// What a vent at `at` joins: the pipe under it, else one beside it.
fn piped(z: i16, net_of: &NetOf, at: (u16, u16), wants: Wants) -> End {
    let mut near = std::iter::once(at).chain(super::nets::beside(at));
    near.find_map(|at| net_at(z, net_of, at, wants))
        .unwrap_or(End::Shut)
}

/// What is at `at`, beside a fitting: a net, or whatever air there is.
fn end(level: &Level, z: i16, net_of: &NetOf, at: Option<(u16, u16)>, wants: Wants) -> End {
    let map = &level.tile_map;
    let Some((x, y)) = at.filter(|&(x, y)| map.in_bounds(x, y)) else {
        return End::Space;
    };
    if let Some(end) = net_at(z, net_of, (x, y), wants) {
        return end;
    }
    match map.tile(x, y) {
        Some(TileKind::Space) => End::Space,
        // Into what a wall leaves of a tile, nothing opens.
        _ if holds_air(map, x, y) && !map.is_blocked(x, y) => End::Room(x, y),
        _ => End::Shut,
    }
}

/// Everything that works on the pipes of a grid, by level, row and column.
pub(super) fn find(def: &PipesDef, levels: &Levels, net_of: &NetOf) -> Vec<Device> {
    let mut found = Vec::new();
    for (z, level) in levels.iter() {
        let map = &level.tile_map;
        let width = usize::from(map.width());
        for (idx, &kind) in map.cells().0.iter().enumerate() {
            if !super::is_fitting(kind) || super::tank(def, kind).is_some() {
                continue;
            }
            let at = ((idx % width) as u16, (idx / width) as u16);
            let set = Fitting::at(level, def, at);
            let faces = map.heading(at.0, at.1);
            let side = |to: Heading| to.step(at.0, at.1);
            let room = End::Room(at.0, at.1);
            let mover = def.mover(kind);
            let from = Wants {
                chosen: set.from,
                likes: mover.and_then(|m| m.behind),
            };
            let to = Wants {
                chosen: set.to,
                likes: mover.and_then(|m| m.ahead),
            };
            let (from, to) = match kind {
                TileKind::AirVent => (piped(z, net_of, at, from), room),
                TileKind::AirIntake => (room, piped(z, net_of, at, to)),
                _ => (
                    end(level, z, net_of, side(faces.opposite()), from),
                    end(level, z, net_of, side(faces), to),
                ),
            };
            found.push(Device {
                z,
                at,
                kind,
                from,
                to,
            });
        }
    }
    found
}

/// Whether any of `devices` has a door or an airlock beside it.
pub(super) fn any_by_door(levels: &Levels, devices: &[Device]) -> bool {
    let is_door = |kind| matches!(kind, Some(TileKind::Door | TileKind::Airlock));
    devices.iter().any(|d| {
        let map = levels.get(d.z).map(|l| &l.tile_map);
        map.is_some_and(|map| super::nets::beside(d.at).any(|(x, y)| is_door(map.tile(x, y))))
    })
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

/// A turn of `device`, which moves gas as `mover` says and is set to `set`.
fn push(
    def: &PipesDef,
    nets: &mut [PipeNet],
    air: &mut Atmosphere,
    device: &Device,
    (mover, set): (&MoverDef, Fitting),
) {
    let ticks = crate::game::atmosphere::MIX_INTERVAL;
    if device.from == device.to {
        return;
    }
    let temperature = match device.from {
        End::Net(net, _) => nets[net].gas.temperature(),
        End::Room(x, y) => u64::from(air.mix(x, y).temperature),
        End::Space | End::Shut => u64::from(ROOM_TEMPERATURE),
    };
    let volume = match device.to {
        End::Net(net, _) => nets[net].volume(def),
        End::Room(..) => TILE,
        End::Space => 0,
        End::Shut => return,
    };
    let most = u64::from(mover.per_tick) * ticks;
    let now = pressure_pa(def, nets, air, device.to);
    let short = (u64::from(set.kpa) * 1000).saturating_sub(now);
    let room = match device.to {
        End::Space => most,
        _ => Gases::amount_for(short, volume, temperature),
    };
    let n = room.min(most);
    if n == 0 {
        return;
    }
    let mut gas = match device.from {
        End::Net(net, _) => nets[net].gas.take_amount(n, set.gas),
        End::Room(x, y) => air.draw(x, y, n, set.gas),
        End::Space | End::Shut => Gases::default(),
    };
    if mover.cleans {
        gas.clean();
    }
    let made = (u64::from(mover.makes) * ticks).min(room.saturating_sub(gas.total()));
    if device.to != End::Space {
        gas.add(Gases::fresh(made));
    }
    match device.to {
        _ if gas.total() == 0 => {}
        End::Net(net, _) => nets[net].gas.add(gas),
        End::Room(x, y) => air.pour(x, y, gas),
        End::Space | End::Shut => {}
    }
}

/// A vent's room short of oxygen gets some of its pipe's: what is taken out
/// of the air as carbon dioxide and what comes by pressure alone are not the
/// same air.
fn enrich(
    nets: &mut [PipeNet],
    air: &mut Atmosphere,
    device: &Device,
    (mover, set): (&MoverDef, Fitting),
) {
    let (End::Net(net, _), End::Room(x, y)) = (device.from, device.to) else {
        return;
    };
    let has = air.mix(x, y).partial_pa(Gas::O2);
    let short = u64::from(mover.oxygen_pa).saturating_sub(has);
    if short == 0 || set.gas.is_some() {
        return;
    }
    let gas = &mut nets[net].gas;
    let most = u64::from(mover.per_tick) * crate::game::atmosphere::MIX_INTERVAL;
    let n = Gases::amount_for(short, TILE, gas.temperature()).min(most);
    let oxygen = gas.take_amount(n, Some(Gas::O2));
    if oxygen.total() > 0 {
        air.pour(x, y, oxygen);
    }
}

/// An open valve: half of what would even its two sides out goes over, of
/// gas and of water.
fn even_out(def: &PipesDef, nets: &mut [PipeNet], device: &Device) {
    let (End::Net(a, _), End::Net(b, _)) = (device.from, device.to) else {
        return;
    };
    even_water(def, nets, (a, b));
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
    let gas = nets[from].gas.take_amount(n.div_ceil(2), None);
    nets[to].gas.add(gas);
}

/// Half of the water that would leave nets `a` and `b` equally full.
fn even_water(def: &PipesDef, nets: &mut [PipeNet], (a, b): (usize, usize)) {
    let (ca, cb) = (nets[a].capacity(def), nets[b].capacity(def));
    let all = nets[a].water + nets[b].water;
    if a == b || all == 0 || ca + cb == 0 {
        return;
    }
    let even = all * ca / (ca + cb);
    let now = nets[a].water;
    nets[a].water = if now > even {
        now - (now - even).div_ceil(2)
    } else {
        now + (even - now) / 2
    };
    nets[b].water = all - nets[a].water;
}

/// Whether the fitting at `at` works: a valve that is open, anything else
/// that is on and has power.
pub(super) fn works(level: &Level, at: (u16, u16), kind: TileKind) -> bool {
    match kind {
        TileKind::PipeValve => {
            level.tile_map.state(at.0, at.1) != Some(TileState::Machine { on: false })
        }
        _ => level.power.powered.binary_search(&at).is_ok(),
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
        match def.mover(device.kind) {
            Some(mover) => {
                let set = Fitting::at(level, def, device.at);
                push(def, nets, &mut level.atmos, device, (mover, set));
                enrich(nets, &mut level.atmos, device, (mover, set));
            }
            None => even_out(def, nets, device),
        }
    }
}

/// The name of the pipe of `layer` in the defs.
pub fn pipe_name(defs: &Defs, layer: u8) -> &str {
    let mut kinds = SubfloorKind::ALL.into_iter();
    let kind = kinds.find(|k| k.pipe_layer() == Some(layer));
    kind.map_or("", |k| &defs.subfloor(k).name)
}
