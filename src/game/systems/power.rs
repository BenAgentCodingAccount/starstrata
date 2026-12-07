//! The power tick system and its per-grid network cache.

use std::collections::VecDeque;

use bevy_ecs::world::World;

use crate::game::grid::{GridId, Grids};
use crate::game::schedule::TickSystem;
use crate::game::systems::decorations;
use crate::game::world::{PlayerCommand, Position};

/// Power system: sets every grid's `PowerStatus` each tick from its tiles
/// and producers (decorations), sharing power across docks.
///
/// Each grid's networks depend only on its tiles, their states and the
/// producers' positions and kinds, so they are cached and found again only
/// when one of those changes: the tile map's generation counter, or the
/// producer list. Sharing power out is cheap and runs every tick.
///
/// A dock joins two networks when each port has a cable beside it (the
/// port's connector): the joined network pools its supply. Nothing else
/// crosses a dock.
pub struct PowerSystem {
    /// One cache per grid: each grid's networks are found on their own.
    caches: std::collections::BTreeMap<GridId, PowerCache>,
}

/// The inputs and result of a grid's last network search.
struct PowerCache {
    generation: u64,
    decorations: Vec<(Position, u16)>,
    networks: crate::game::power::GridNetworks,
}

impl PowerSystem {
    pub fn new() -> Self {
        Self {
            caches: std::collections::BTreeMap::new(),
        }
    }
}

impl Default for PowerSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl TickSystem for PowerSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let all_decorations = decorations(world);
        let ids: Vec<GridId> = grids.iter().map(|g| g.id).collect();
        for grid in grids.iter() {
            let decorations: Vec<(Position, u16)> = all_decorations
                .iter()
                .filter(|(p, _)| p.grid == grid.id)
                .copied()
                .collect();
            let generation = grid.tile_map.generation();
            let fresh = matches!(
                self.caches.get(&grid.id),
                Some(c) if c.generation == generation && c.decorations == decorations
            );
            if !fresh {
                let networks = crate::game::power::grid_networks(&grid.tile_map, &decorations);
                self.caches.insert(
                    grid.id,
                    PowerCache {
                        generation,
                        decorations,
                        networks,
                    },
                );
            }
        }
        let nets: Vec<&crate::game::power::GridNetworks> =
            ids.iter().map(|id| &self.caches[id].networks).collect();
        let index = |id: GridId| ids.iter().position(|g| *g == id);
        let joins: Vec<((usize, usize), (usize, usize))> = grids
            .docks
            .links()
            .iter()
            .filter_map(|l| {
                let (pg, cg) = (index(l.parent.grid)?, index(l.child.grid)?);
                let pn = nets[pg].touching(l.parent.tile.0, l.parent.tile.1)?;
                let cn = nets[cg].touching(l.child.tile.0, l.child.tile.1)?;
                Some(((pg, pn), (cg, cn)))
            })
            .collect();
        let statuses = crate::game::power::share_across(&nets, &joins);
        for (grid, status) in grids.iter_mut().zip(statuses) {
            grid.power = status;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn power_updates_when_a_reactor_appears_without_tile_changes() {
        use crate::game::world::Decoration;
        // Cable line y = 5, x 2..=6, with a machine above (4, 4). No reactor.
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        for x in 2..=6 {
            let _ = map.set_tile(x, 5, TileKind::Cable);
        }
        let _ = map.set_tile(4, 4, TileKind::Machine);
        let mut engine = GameEngine::new(map);

        // Correct before the first tick: one network, no supply.
        assert!(engine.power_status().powered.is_empty());
        assert_eq!(engine.power_status().networks.len(), 1);
        engine.tick();
        assert!(engine.power_status().powered.is_empty());

        // A reactor appears next to the cable; no tile changes at all.
        engine
            .ecs
            .spawn((Position::primary(4, 6), Decoration { kind: 1 }));
        engine.tick();
        assert_eq!(engine.power_status().powered, vec![(4, 4)]);
        assert_eq!(engine.power_status().networks[0].supply, 20);

        // It moves away from the cable: power goes again.
        let mut q = engine.ecs.query::<(&mut Position, &Decoration)>();
        for (mut pos, _) in q.iter_mut(&mut engine.ecs) {
            pos.y = 8;
        }
        engine.tick();
        assert!(engine.power_status().powered.is_empty());
    }

    #[test]
    fn demo_power_status_after_one_tick() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();

        let status = engine.power_status();
        // 1 network: reactor + cable line + vertical cable to reactor.
        assert_eq!(status.networks.len(), 1);
        let net = &status.networks[0];
        assert_eq!(net.supply, 20);
        // 3 machines on x 8 + 2 lamps x 2 = 28.
        assert_eq!(net.demand, 28);
        assert_eq!(net.machines, 5);
        assert_eq!(net.powered_machines, 2);
        // Consumers shed in (y, x) order, mixing lamps and machines:
        // (76,95) machine 8, (76,96) lamp 2, (76,103) machine 8,
        // (76,107) lamp 2 -> running 20; (76,111) machine 8 shed.
        assert_eq!(
            status.powered,
            vec![(95, 76), (96, 76), (103, 76), (107, 76)]
        );
    }
}
