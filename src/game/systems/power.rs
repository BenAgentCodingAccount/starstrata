//! The power tick system and its per-level network cache.

use bevy_ecs::system::Local;
use bevy_ecs::world::World;

use crate::game::defs::{BatteryDef, Defs};
use crate::game::grid::{GridId, Grids};
use crate::game::power::battery::{own_of, Banks, Charges};
use crate::game::power::{draw_of, join_all, NetRef, Shared};
use crate::game::schedule::with_grids;
use crate::game::systems::producers;
use crate::game::world::TileKind;

/// Power system: sets every level's `PowerStatus` each tick from its tiles
/// and producers (decorations), sharing power across docks.
///
/// Each level's networks depend only on its tiles, their states, the
/// producers (position and output) and the draws (definitions and tile
/// overrides, and what each fabricator makes), so they are cached and found again only when one of those
/// changes. Sharing power out is cheap, and done again only when they, the
/// joins or what a battery holds change.
///
/// A dock joins two networks when each port has a cable beside it (the
/// port's connector): the joined network pools its supply. Nothing else
/// crosses a dock.
///
/// A cable riser with a riser on the same tile of the level above joins
/// the networks beside each of them the same way (`docs/design/z-levels.md`,
/// *Air, light and power*).
pub struct PowerState {
    /// One cache per level: each level's networks are found on their own.
    caches: std::collections::BTreeMap<(GridId, i16), PowerCache>,
    /// The last sharing of power over every level's networks, kept while
    /// no level's networks and no join between them change.
    shared: Option<SharedCache>,
}

/// The inputs and result of the last [`crate::game::power::share_across`].
/// Sharing depends on nothing else, so it is reused while these match.
struct SharedCache {
    /// The levels shared over, in order.
    ids: Vec<(GridId, i16)>,
    /// The docks the joins were found with.
    links: Vec<crate::game::dock::DockLink>,
    /// The joins across docks and riser pairs.
    joins: Vec<(NetRef, NetRef)>,
    /// What a battery holds and passes.
    battery: BatteryDef,
    /// What each level's batteries held, in `ids` order.
    charges: Vec<Charges>,
    /// Each level's status, in `ids` order, and what the batteries hold
    /// after it.
    result: Shared,
}

/// The inputs and result of a level's last network search.
struct PowerCache {
    /// Its tiles' `doorless_generation`.
    generation: u64,
    producers: Vec<crate::game::power::Producer>,
    /// Each tile kind's definition draw, in `TileKind::ALL` order.
    draws: Vec<u32>,
    /// Whether its grid's mining modules were switched on: off, they draw
    /// nothing.
    mining_on: bool,
    /// What its fabricators at work and its radars pinging drew, in place of their tile's draw.
    demands: std::collections::BTreeMap<(u16, u16), u32>,
    /// The level's `overrides_generation` they were found with.
    overrides_generation: u64,
    networks: crate::game::power::GridNetworks,
    /// Each tile's network.
    tiles: std::sync::Arc<crate::game::power::TileNetworks>,
    /// The level's cable risers, row-major.
    risers: Vec<(u16, u16)>,
}

impl PowerState {
    pub fn new() -> Self {
        Self {
            caches: std::collections::BTreeMap::new(),
            shared: None,
        }
    }
}

impl Default for PowerState {
    fn default() -> Self {
        Self::new()
    }
}

impl PowerState {
    /// One tick's update: every level's status, then its batteries filled
    /// or emptied by what was over or short.
    pub(crate) fn tick(&mut self, world: &mut World, grids: &mut Grids) {
        for grid in grids.iter_mut() {
            for (_, level) in grid.levels.iter_mut() {
                let map = &level.tile_map;
                // A battery that broke or was taken down loses its charge.
                level
                    .batteries
                    .retain(|&(x, y), _| map.tile(x, y) == Some(TileKind::Battery));
            }
        }
        self.run(world, grids);
        let Some(shared) = &self.shared else { return };
        for &(i, at, charge) in &shared.result.charges {
            let (grid, z) = shared.ids[i];
            if let Some(level) = grids.get_mut(grid).and_then(|g| g.level_mut(z)) {
                level.batteries.insert(at, charge);
            }
        }
    }

    /// Set every level's status from the world as it is, keeping the
    /// caches for the next time. Batteries keep their charge, so a loaded
    /// game can call it before its first tick.
    pub(crate) fn run(&mut self, world: &mut World, grids: &mut Grids) {
        let all_producers = producers(world);
        let defs = world.resource::<Defs>();
        let draws: Vec<u32> = crate::game::world::TileKind::ALL
            .iter()
            .map(|k| defs.tile(*k).power_draw)
            .collect();
        // Every level of every grid, in grid order then lowest first.
        let mut ids: Vec<(GridId, i16)> = Vec::new();
        // Whether any level's networks were found again this tick.
        let mut rebuilt = false;
        for grid in grids.iter() {
            for (z, level) in grid.levels.iter() {
                ids.push((grid.id, z));
                let producers: Vec<crate::game::power::Producer> = all_producers
                    .iter()
                    .filter(|p| p.at.grid == grid.id && p.at.z == z)
                    .copied()
                    .collect();
                let generation = level.tile_map.doorless_generation();
                let mut demands = crate::game::fabricator::draws(level, defs);
                demands.extend(crate::game::sensors::draws(level, defs));
                let fresh = matches!(
                    self.caches.get(&(grid.id, z)),
                    Some(c) if c.generation == generation
                        && c.producers == producers
                        && c.draws == draws
                        && c.mining_on == grid.mining_on
                        && c.demands == demands
                        && c.overrides_generation == level.overrides_generation()
                );
                if !fresh {
                    rebuilt = true;
                    let networks = crate::game::power::grid_networks(
                        &level.tile_map,
                        &producers,
                        |x, y, kind| {
                            if kind == TileKind::MiningModule && !grid.mining_on {
                                return 0;
                            }
                            let its = level.tile_override(x, y);
                            let draw = demands.get(&(x, y)).copied();
                            draw_of(its, draw.unwrap_or(defs.tile(kind).power_draw))
                        },
                        |kind| defs.fixture(kind).power_draw,
                    );
                    let tiles = std::sync::Arc::new(crate::game::power::TileNetworks::new(
                        &networks, &producers,
                    ));
                    self.caches.insert(
                        (grid.id, z),
                        PowerCache {
                            generation,
                            producers,
                            tiles,
                            draws: draws.clone(),
                            mining_on: grid.mining_on,
                            demands,
                            overrides_generation: level.overrides_generation(),
                            networks,
                            risers: crate::game::power::risers(&level.tile_map),
                        },
                    );
                }
            }
        }
        let nets: Vec<&crate::game::power::GridNetworks> =
            ids.iter().map(|id| &self.caches[id].networks).collect();
        // The joins change only with the networks and the docks.
        let same = |s: &&SharedCache| !rebuilt && s.ids == ids && s.links == grids.docks.links();
        let joins = match self.shared.as_ref().filter(same) {
            Some(shared) => shared.joins.clone(),
            None => self.joins(grids, &ids),
        };
        let battery = defs.battery();
        let charges: Vec<Charges> = grids
            .iter()
            .flat_map(|g| g.levels.iter().map(|(_, l)| l.batteries.clone()))
            .collect();
        let reuse = !rebuilt
            && self.shared.as_ref().is_some_and(|s| {
                s.ids == ids && s.joins == joins && s.battery == battery && s.charges == charges
            });
        if reuse {
            // Every level still holds the status written when it was shared.
            return;
        }
        let levels = grids.iter().flat_map(|g| g.levels.iter());
        let own: Vec<_> = levels.map(|(_, l)| own_of(l, battery)).collect();
        let banks = Banks {
            def: battery,
            own: &own,
            charges: &charges,
        };
        let result = crate::game::power::share_across(&nets, &joins, &banks);
        let shared = self.shared.insert(SharedCache {
            ids: ids.clone(),
            links: grids.docks.links().to_vec(),
            joins,
            battery,
            charges,
            result,
        });
        let mut statuses = shared.result.statuses.iter().cloned();
        for grid in grids.iter_mut() {
            for (z, level) in grid.levels.iter_mut() {
                if let Some(mut status) = statuses.next() {
                    status.tiles = self.caches[&(grid.id, z)].tiles.clone();
                    level.power = status;
                }
            }
        }
    }

    /// The networks joined across docks and riser pairs: `ids` are the
    /// levels, each with its cache up to date.
    fn joins(&self, grids: &Grids, ids: &[(GridId, i16)]) -> Vec<(NetRef, NetRef)> {
        let nets: Vec<&crate::game::power::GridNetworks> =
            ids.iter().map(|id| &self.caches[id].networks).collect();
        let index = |id: GridId, z: i16| ids.iter().position(|g| *g == (id, z));
        let mut joins: Vec<(NetRef, NetRef)> = Vec::new();
        for l in grids.docks.links() {
            let (Some(pg), Some(cg)) = (
                index(l.parent.grid, l.parent.z),
                index(l.child.grid, l.child.z),
            ) else {
                continue;
            };
            let pn = nets[pg].touching(l.parent.tile.0, l.parent.tile.1);
            let cn = nets[cg].touching(l.child.tile.0, l.child.tile.1);
            joins.extend(join_all((pg, &pn), (cg, &cn)));
        }
        // Riser pairs: a riser and the riser right above it.
        for (low, &(grid, z)) in ids.iter().enumerate() {
            let Some(high) = z.checked_add(1).and_then(|up| index(grid, up)) else {
                continue;
            };
            let above = &self.caches[&ids[high]].risers;
            for &(x, y) in &self.caches[&(grid, z)].risers {
                let paired = above
                    .binary_search_by_key(&(y, x), |&(ax, ay)| (ay, ax))
                    .is_ok();
                if paired {
                    let (a, b) = (nets[low].touching(x, y), nets[high].touching(x, y));
                    joins.extend(join_all((low, &a), (high, &b)));
                }
            }
        }
        joins
    }
}

/// The power system: `PowerState::tick` each tick, its caches kept
/// between ticks.
pub fn power_system(world: &mut World, mut state: Local<PowerState>) {
    with_grids(world, |world, grids| {
        state.tick(world, grids);
        // Then fuel burns, by what this tick drew: a reactor that runs dry
        // puts out nothing from the next.
        crate::game::power::fuel::burn(world, grids);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::{Stat, StatOverrides};
    use crate::game::test_support::*;

    /// A cable line at y = 5 (x 2..=6) with a reactor below (4, 6) and three
    /// machines above it at x = 3, 4, 5. The reactor puts out 20 and each
    /// machine draws 8, so two of the three are powered.
    fn three_machines_one_reactor() -> (GameEngine, bevy_ecs::entity::Entity) {
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        for x in 2..=6 {
            let _ = map.lay(x, 5, crate::game::world::SubfloorKind::Cable);
        }
        for x in 3..=5 {
            let _ = map.set_tile(x, 4, TileKind::Machine);
        }
        let mut engine = GameEngine::new(map);
        weaken_reactors(&mut engine);
        let reactor = engine.spawn_with_id((
            Position::primary(4, 6),
            crate::game::world::Decoration { kind: 1 },
        ));
        engine.tick();
        assert_eq!(engine.power_status().networks[0].supply, 20);
        assert_eq!(engine.power_status().powered.len(), 2);
        (engine, reactor)
    }

    #[test]
    fn a_reactor_override_changes_only_that_reactor() {
        let (mut engine, reactor) = three_machines_one_reactor();
        let mut o = StatOverrides::default();
        o.set(Stat::PowerOutput, 24);
        engine.ecs.entity_mut(reactor).insert(o);
        engine.tick();
        assert_eq!(engine.power_status().networks[0].supply, 24);
        assert_eq!(engine.power_status().powered.len(), 3);
        // The definition is untouched.
        assert_eq!(engine.defs().power_output(1), WEAK);
        // Saves keep the override.
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
        loaded.tick();
        engine.tick();
        assert_eq!(loaded.power_status(), engine.power_status());
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    }

    #[test]
    fn a_tile_override_changes_one_machine_until_it_is_rebuilt() {
        let (mut engine, _) = three_machines_one_reactor();
        let tile_override = crate::game::grid::TileOverride {
            kind: TileKind::Machine,
            stats: {
                let mut o = StatOverrides::default();
                o.set(Stat::PowerDraw, 4);
                o
            },
        };
        engine
            .grids_mut()
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .set_tile_override(3, 4, tile_override);
        engine.tick();
        // 4 + 8 + 8 = 20: all three fit now.
        assert_eq!(engine.power_status().networks[0].demand, 20);
        assert_eq!(engine.power_status().powered.len(), 3);
        // Saves keep it.
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
        loaded.tick();
        assert_eq!(loaded.power_status(), engine.power_status());
        // Rebuilt as a lamp, the tile no longer takes the override (it was
        // made for a machine): the lamp draws its definition's 2.
        let map = &mut engine
            .grids_mut()
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map;
        let _ = map.set_tile(3, 4, TileKind::Lamp);
        engine.tick();
        assert_eq!(engine.power_status().networks[0].demand, 18);
    }

    #[test]
    fn power_updates_when_a_reactor_appears_without_tile_changes() {
        use crate::game::world::Decoration;
        // Cable line y = 5, x 2..=6, with a machine above (4, 4). No reactor.
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        for x in 2..=6 {
            let _ = map.lay(x, 5, crate::game::world::SubfloorKind::Cable);
        }
        let _ = map.set_tile(4, 4, TileKind::Machine);
        let mut engine = GameEngine::new(map);
        weaken_reactors(&mut engine);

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
        // One network: every room's cable run, joined through the corridor,
        // with engineering's reactor and, through the risers, the reactor
        // hall's 4 below, and the decks' lights.
        assert_eq!(status.networks.len(), 1);
        let net = &status.networks[0];
        assert_eq!(net.supply, 5 * 120);
        // The two suit rooms' pumps are off. 4 machines x 8, the telescope and passive radar (3 each), the active radar (4) and
        // two consoles x 2, the medbay's sleeper (6) and body scanner (4), two rechargers x 4,
        // two refineries x 40, two fabricators x 2, 22 air intakes and 14 vents x 1, two air
        // supplies x 8, the ice melter (3), an oxygen generator (2) (the decks' too), 60 wall lights here and 21 on
        // the decks x 2, 20 wall screens and 6 status strips x 1, the morgue's incinerator (4) and ejection chute (1), 21 hydroponics trays, the stove and the lounge's two arcade cabinets x 1.
        assert_eq!(
            net.demand,
            4 * 8
                + 3
                + 3
                + 4
                + 2 * 2
                + 6
                + 4
                + 2 * 4
                + 2 * 40
                + 2 * 2
                + 22
                + 14
                + 2 * 8
                + 3
                + 2
                + (60 + 21) * 2
                + 20
                + 6
                + 2
                + 4
                + 1
                + 21
                + 1
        );
        assert_eq!((net.machines, net.powered_machines), (90, 88));
        assert_eq!(status.powered.len(), 70);
        assert_eq!(
            status.powered_fixtures.len(),
            engine.tile_map().fixtures().len()
        );
    }

    /// The demo with its reactor hall emptied: the reactors below and every
    /// cable and riser on level −1 taken away, so the deck is bare floor
    /// again.
    fn quiet_lower_deck() -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        let below: Vec<_> = engine
            .ecs
            .query::<(bevy_ecs::entity::Entity, &Position)>()
            .iter(&engine.ecs)
            .filter(|(_, p)| p.z == -1)
            .map(|(e, _)| e)
            .collect();
        for e in below {
            engine.ecs.despawn(e);
        }
        let lower = &mut engine
            .grids_mut()
            .primary_mut()
            .level_mut(-1)
            .unwrap()
            .tile_map;
        for y in 0..lower.height() {
            for x in 0..lower.width() {
                if lower.tile(x, y) == Some(TileKind::CableRiser) {
                    lower.set_tile(x, y, TileKind::Floor).unwrap();
                }
                lower
                    .set_laid(x, y, crate::game::world::SubfloorSet::EMPTY)
                    .unwrap();
            }
        }
        engine
    }

    /// [`quiet_lower_deck`] with a lamp at (80, 98), cabled east to
    /// (82, 98), and a riser at (83, 98) on level −1. With `upper`, a
    /// riser at (83, 98) on level 0 too, cabled east to engineering's
    /// network at (86, 98).
    fn lower_deck_lamp(upper: bool) -> GameEngine {
        let mut engine = quiet_lower_deck();
        let grid = engine.grids_mut().primary_mut();
        let lower = &mut grid.level_mut(-1).unwrap().tile_map;
        lower.set_tile(80, 98, TileKind::Lamp).unwrap();
        for x in 81..=82 {
            lower
                .lay(x, 98, crate::game::world::SubfloorKind::Cable)
                .unwrap();
        }
        lower.set_tile(83, 98, TileKind::CableRiser).unwrap();
        if upper {
            let base = &mut grid.level_mut(0).unwrap().tile_map;
            base.set_tile(83, 98, TileKind::CableRiser).unwrap();
            for x in 84..=85 {
                base.lay(x, 98, crate::game::world::SubfloorKind::Cable)
                    .unwrap();
            }
        }
        engine.tick();
        engine
    }

    #[test]
    fn a_riser_pair_carries_power_between_levels() {
        let lit = |engine: &GameEngine| {
            let lower = engine.grids().primary().level(-1).unwrap();
            lower.power.powered.contains(&(80, 98))
        };
        assert!(!lit(&lower_deck_lamp(false)), "a lone riser joins nothing");
        let engine = lower_deck_lamp(true);
        assert!(lit(&engine), "the reactor on level 0 feeds the lamp below");
        let one = engine.defs().power_output(1);
        // Both levels report the joined network's totals.
        let lower = &engine.grids().primary().level(-1).unwrap().power;
        let base = &engine.grids().primary().level(0).unwrap().power;
        assert_eq!(lower.networks[0].supply, one);
        assert!(base.networks.iter().any(|n| n.supply == one));
    }

    #[test]
    fn a_riser_joins_every_network_beside_it() {
        // A second lamp below, on its own cable north of the riser.
        let mut engine = lower_deck_lamp(true);
        let lower = &mut engine
            .grids_mut()
            .primary_mut()
            .level_mut(-1)
            .unwrap()
            .tile_map;
        lower.set_tile(83, 96, TileKind::Lamp).unwrap();
        lower
            .lay(83, 97, crate::game::world::SubfloorKind::Cable)
            .unwrap();
        engine.tick();
        let lower = &engine.grids().primary().level(-1).unwrap().power;
        assert_eq!(lower.networks.len(), 2, "two networks below");
        assert!(lower.powered.contains(&(80, 98)), "the west lamp");
        assert!(lower.powered.contains(&(83, 96)), "and the north lamp");
    }
}
