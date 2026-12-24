//! The power readout of a level for drawing ([`PowerView`]): what is
//! unpowered, and which lights are dark.

use super::PowerView;
use crate::game::fast_hash::FastSet;
use crate::game::level::Level;

/// Build the [`PowerView`] for a snapshot from a level's current
/// `PowerStatus` (without its generators, which need the engine), and its
/// `switched` tiles, by `(x, y)`.
pub fn power_view(level: &Level, switched: &[(u16, u16)]) -> PowerView {
    let power_status = &level.power;
    let powered: FastSet<(u16, u16)> = power_status.powered.iter().copied().collect();

    let unpowered_machines = switched
        .iter()
        .copied()
        .filter(|at| !powered.contains(at))
        .collect();

    PowerView {
        unpowered_machines,
        networks: power_status.networks.clone(),
        generators: Vec::new(),
        dark_lights: Vec::new(),
        light_loads: Vec::new(),
    }
}

/// Those of `lamps` (the tiles whose kind gives light, by `(x, y)`) not
/// shining now: unpowered or switched off.
pub fn dark_lights(level: &Level, lamps: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let shining: FastSet<(u16, u16)> = level.light.sources().iter().map(|s| (s.x, s.y)).collect();
    let dark = |at: &(u16, u16)| !shining.contains(at);
    lamps.iter().copied().filter(dark).collect()
}

#[cfg(test)]
mod tests {
    use crate::game::world::TileKind;
    use crate::game::{GameEngine, GridId};
    use crate::render::snapshot::build_snapshot;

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
        let snapshot = build_snapshot(&engine);
        assert_eq!((snapshot.grids.id, snapshot.level), (GridId::PRIMARY, 0));
        let (dark, unpowered) = (
            snapshot.power.dark_lights,
            snapshot.power.unpowered_machines,
        );
        for at in &machines {
            let is_dark = dark.binary_search(at).is_ok();
            assert_eq!(is_dark, unpowered.contains(at), "machine at {at:?}");
        }
        assert!(dark.windows(2).all(|w| w[0] < w[1]), "sorted");
    }
}
