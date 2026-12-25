//! Pipes, pumps, valves and tanks as their windows show them.

use crate::game::atmosphere::{Gas, GAS_ALL, GAS_COUNT};
use crate::game::defs::Defs;
use crate::game::grid::Grid;
use crate::game::level::Level;
use crate::game::pipes::{pipe_name, End, Fitting, Gases, PipeNet, LAYERS, TANK};
use crate::game::world::{SubfloorKind, TileKind};

use super::MachineIs;

/// The gas in a run of pipe or a tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GasView {
    pub pressure_pa: u64,
    /// In hundredths of a kelvin.
    pub temperature_ck: u64,
    /// Each gas's part, in thousandths, in the order of `GAS_ALL`.
    pub parts: [u16; GAS_COUNT],
}

impl GasView {
    fn of(gas: &Gases, volume: u64) -> Self {
        Self {
            pressure_pa: gas.pressure_pa(volume),
            temperature_ck: gas.temperature(),
            parts: GAS_ALL.map(|g: Gas| gas.permille(g)),
        }
    }

    /// What is in `net`.
    pub(super) fn of_net(net: &PipeNet, defs: &Defs) -> Self {
        Self::of(&net.gas, net.volume(&defs.pipes))
    }
}

/// One side of a pump or valve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndView {
    /// "Blue Pipe", "the room".
    pub name: String,
    /// `None` where there is nothing to press.
    pub pressure_pa: Option<u64>,
    /// The layer its button joins next, `None` for the lowest there is;
    /// there is no button with only one to join.
    pub next: Option<Option<u8>>,
}

/// The layer after `chosen` of those in `there`, round again at the end.
fn next_layer(there: &[u8], chosen: Option<u8>) -> Option<Option<u8>> {
    let after = there
        .iter()
        .copied()
        .find(|&l| chosen.is_none_or(|c| l > c));
    let more = there.len() > 1 || chosen.is_some_and(|c| !there.contains(&c));
    more.then_some(after)
}

/// The pipe layers on `tiles`, in order.
fn layers_on(level: &Level, tiles: &[(u16, u16)]) -> Vec<u8> {
    let laid = |l: &u8| {
        let mut on = tiles
            .iter()
            .flat_map(|&(x, y)| level.tile_map.laid(x, y).kinds());
        on.any(|k: SubfloorKind| k.pipe_layer() == Some(*l))
    };
    LAYERS.into_iter().filter(laid).collect()
}

fn end_view(
    defs: &Defs,
    grid: &Grid,
    level: &Level,
    (end, side, chosen): (End, &[(u16, u16)], Option<u8>),
) -> EndView {
    let (name, pressure_pa) = match end {
        End::Net(net, layer) => {
            let name = match layer {
                TANK => defs.tile(TileKind::GasTank).name.as_str(),
                layer => pipe_name(defs, layer),
            };
            let net = grid.pipes.nets.get(net);
            (name, net.map(|n| n.pressure_pa(&defs.pipes)))
        }
        End::Room(x, y) => ("the room", Some(level.atmos.mix(x, y).pressure_pa())),
        End::Space => ("open space", Some(0)),
        End::Shut => ("nothing", None),
    };
    let there = layers_on(level, side);
    EndView {
        name: name.to_string(),
        pressure_pa,
        next: next_layer(&there, chosen),
    }
}

/// `at` and the tiles beside it.
fn near(at: (u16, u16)) -> Vec<(u16, u16)> {
    let beside = crate::game::world::Heading::ALL.into_iter();
    let beside = beside.filter_map(|h| h.step(at.0, at.1));
    std::iter::once(at).chain(beside).collect()
}

/// How the pump, valve or tank at `at` on level `z` stands.
pub(super) fn fitting(defs: &Defs, grid: &Grid, z: i16, at: (u16, u16)) -> Option<MachineIs> {
    let level = grid.level(z)?;
    let set = Fitting::at(level, &defs.pipes, at);
    if level.tile_map.tile(at.0, at.1) == Some(TileKind::GasTank) {
        let there = layers_on(level, &near(at)[1..]);
        let joins = set.from.filter(|l| there.contains(l)).or(match set.from {
            None => there.first().copied(),
            Some(_) => None,
        });
        return Some(MachineIs::Tank {
            gas: GasView::of_net(grid.pipes.net_at(z, at, TANK)?, defs),
            joins: joins.map(|l| pipe_name(defs, l).to_string()),
            next: next_layer(&there, set.from),
            most_kpa: defs.pipes.most_kpa,
        });
    }
    let device = grid.pipes.device_at(z, at)?;
    let faces = level.tile_map.heading(at.0, at.1);
    let (behind, ahead) = match device.kind {
        TileKind::AirVent => (near(at), Vec::new()),
        TileKind::AirIntake => (Vec::new(), near(at)),
        _ => (
            Vec::from_iter(faces.opposite().step(at.0, at.1)),
            Vec::from_iter(faces.step(at.0, at.1)),
        ),
    };
    let from = end_view(defs, grid, level, (device.from, &behind, set.from));
    let to = end_view(defs, grid, level, (device.to, &ahead, set.to));
    Some(match device.kind {
        kind if kind != TileKind::PipeValve => MachineIs::Mover {
            kind,
            from,
            to,
            gas: set.gas,
            kpa: set.kpa,
            most_kpa: defs.pipes.most_kpa,
            step_kpa: defs.pipes.step_kpa,
        },
        _ => MachineIs::Valve { from, to },
    })
}
