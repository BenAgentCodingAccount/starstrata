//! The power readout of a level for drawing ([`PowerView`]): what is
//! unpowered, and which lights are dark.

use std::collections::HashSet;

use super::PowerView;
use crate::game::level::Level;
use crate::game::world::TileKind;
use crate::game::Defs;

/// Build the [`PowerView`] for a snapshot from a level's current
/// `PowerStatus` (without its generators, which need the engine).
pub fn power_view(level: &Level) -> PowerView {
    let power_status = &level.power;
    let powered: HashSet<(u16, u16)> = power_status.powered.iter().copied().collect();

    let tile_map = &level.tile_map;
    let width = usize::from(tile_map.width());
    let mut unpowered_machines: Vec<(u16, u16)> = tile_map
        .cells()
        .0
        .iter()
        .enumerate()
        .filter(|&(_, &kind)| kind.is_switched())
        .map(|(idx, _)| ((idx % width) as u16, (idx / width) as u16))
        .filter(|at| !powered.contains(at))
        .collect();
    unpowered_machines.sort();

    PowerView {
        unpowered_machines,
        networks: power_status.networks.clone(),
        generators: Vec::new(),
        dark_lights: Vec::new(),
        light_loads: Vec::new(),
    }
}

/// Every tile whose kind gives light (a lamp, a machine) but that is not
/// shining now (unpowered or switched off), sorted by `(x, y)`.
pub fn dark_lights(level: &Level, defs: &Defs) -> Vec<(u16, u16)> {
    let shining: HashSet<(u16, u16)> = level.light.sources().iter().map(|s| (s.x, s.y)).collect();
    // Which kinds shine, looked up once rather than per tile.
    let lit = TileKind::ALL.map(|kind| kind != TileKind::Space && defs.tile(kind).light > 0);
    let width = usize::from(level.tile_map.width());
    let mut dark: Vec<(u16, u16)> = level
        .tile_map
        .cells()
        .0
        .iter()
        .enumerate()
        .filter(|&(_, &kind)| lit[kind as usize])
        .map(|(idx, _)| ((idx % width) as u16, (idx / width) as u16))
        .filter(|at| !shining.contains(at))
        .collect();
    dark.sort_unstable();
    dark
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GameEngine, GridId};

    #[test]
    fn a_machine_is_dark_exactly_while_it_is_unpowered() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let level = engine
            .grids()
            .get(GridId::PRIMARY)
            .unwrap()
            .level(0)
            .unwrap();
        let width = usize::from(level.tile_map.width());
        let machines: Vec<(u16, u16)> = level
            .tile_map
            .cells()
            .0
            .iter()
            .enumerate()
            .filter(|&(_, &k)| k == TileKind::Machine)
            .map(|(i, _)| ((i % width) as u16, (i / width) as u16))
            .collect();
        assert!(!machines.is_empty(), "the demo has machines");
        let dark = dark_lights(level, engine.defs());
        let unpowered = power_view(level).unpowered_machines;
        for at in &machines {
            let is_dark = dark.binary_search(at).is_ok();
            assert_eq!(is_dark, unpowered.contains(at), "machine at {at:?}");
        }
        assert!(dark.windows(2).all(|w| w[0] < w[1]), "sorted");
    }
}
