//! Saving, loading and hashing an engine: `GameEngine::sim_state`,
//! `GameEngine::from_sim_state`, `GameEngine::canonical_hash`, and the
//! per-grid save records. Derived state (power, light) is rebuilt after a
//! load, never saved.

use std::collections::HashMap;
use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::atmosphere::{Atmosphere, GAS_COUNT};
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::engine::{DesignatedPlayer, GameEngine, NextPersistId};
use crate::game::grid::{Grid, GridId, GridTransform, Grids};
use crate::game::lighting::compute_light_map;
use crate::game::rng::SimRng;
use crate::game::schedule::{default_schedule, TickSystem};
use crate::game::state::RoutineRecord;
use crate::game::systems::{decorations, PowerSystem};
use crate::game::world::{
    discriminant_to_tile, Decoration, MoveSpeed, OpenedDoor, Path, PlayerCommand, Position,
    Routine, StepCooldown, TileKind, TileMap, TileState, Underlay, WorkingOn,
};

/// The save record of one grid.
fn grid_record(grid: &Grid) -> crate::game::state::GridRecord {
    let map = &grid.tile_map;
    let (w, h) = (map.width(), map.height());
    let mut tiles = Vec::with_capacity(w as usize * h as usize);
    let mut subfloor = Vec::with_capacity(w as usize * h as usize);
    let mut tile_states = Vec::new();
    for y in 0..h {
        for x in 0..w {
            tiles.push(map.tile(x, y).expect("tile in bounds") as u8);
            subfloor.push(map.has_subfloor(x, y));
            if let Some(state) = map.state(x, y) {
                let (kind, value) = match state {
                    TileState::Door { open } => (0u8, open),
                    TileState::Airlock { sealed } => (1u8, !sealed), // store "open" = !sealed
                    TileState::Machine { on } => (2u8, on),
                };
                tile_states.push(crate::game::state::TileStateRecord { x, y, kind, value });
            }
        }
    }
    let t = grid.transform;
    crate::game::state::GridRecord {
        id: grid.id.0,
        transform: (t.x, t.y, t.angle),
        anchored: grid.anchored,
        velocity: (grid.velocity.x, grid.velocity.y, grid.velocity.angle),
        tile_overrides: grid.tile_overrides.clone(),
        tile_headings: map.headings().clone(),
        map_width: w,
        map_height: h,
        tiles,
        underlay: map.underlay() as u8,
        subfloor,
        atmos_amounts: grid.atmos.amounts.to_vec(),
        atmos_temperatures: grid.atmos.temperatures.clone(),
        atmos_energy: grid.atmos.energy().to_vec(),
        tile_states,
    }
}

/// Rebuild a grid from its save record. Power and light are derived and
/// left empty: the engine recomputes them after loading.
fn grid_from_record(record: &crate::game::state::GridRecord) -> Grid {
    let (w, h) = (record.map_width, record.map_height);
    let mut tile_map = TileMap::filled(w, h, TileKind::Floor);
    for (idx, &tile_byte) in record.tiles.iter().enumerate() {
        let x = (idx % w as usize) as u16;
        let y = (idx / w as usize) as u16;
        if let Ok(kind) = discriminant_to_tile(tile_byte) {
            let _ = tile_map.set_tile(x, y, kind);
        }
    }
    // Grid-wide underlay (0 = Ground, 1 = Space).
    tile_map.set_underlay(if record.underlay == 1 {
        Underlay::Space
    } else {
        Underlay::Ground
    });
    for (idx, &flag) in record.subfloor.iter().enumerate() {
        let x = (idx % w as usize) as u16;
        let y = (idx / w as usize) as u16;
        let _ = tile_map.set_subfloor(x, y, flag);
    }
    for ts in &record.tile_states {
        let state = match ts.kind {
            0 => TileState::Door { open: ts.value },
            1 => TileState::Airlock { sealed: !ts.value },
            2 => TileState::Machine { on: ts.value },
            _ => continue,
        };
        let _ = tile_map.set_state(ts.x, ts.y, state);
    }
    for (&(x, y), &heading) in &record.tile_headings {
        let _ = tile_map.set_heading(x, y, heading);
    }
    let (x, y, angle) = record.transform;
    let mut grid = Grid::new(
        GridId(record.id),
        tile_map,
        GridTransform { x, y, angle },
        record.anchored,
    );
    grid.tile_overrides = record.tile_overrides.clone();
    let (vx, vy, vangle) = record.velocity;
    grid.velocity = crate::game::grid::GridVelocity {
        x: vx,
        y: vy,
        angle: vangle,
    };
    // Restore the air when the saved arrays fit the map; otherwise leave it
    // empty.
    let cells = w as usize * h as usize;
    if record.atmos_amounts.len() == GAS_COUNT
        && record.atmos_amounts.iter().all(|a| a.len() == cells)
        && record.atmos_temperatures.len() == cells
        && record.atmos_energy.len() == cells
    {
        grid.atmos = Atmosphere::from_parts(
            w,
            h,
            record.atmos_amounts.clone(),
            record.atmos_temperatures.clone(),
            record.atmos_energy.clone(),
        );
    }
    grid
}

impl GameEngine {
    /// Rebuild every grid's `PowerStatus` from its tiles and decorations.
    pub(super) fn rebuild_power_status(&mut self) {
        // The same rules as every tick, docks included.
        PowerSystem::new().run(&mut self.ecs, &mut self.grids, 0, &mut VecDeque::new());
    }

    /// Recompute every grid's derived `LightMap` from its tiles, power,
    /// reactors and (on the player's grid) the player's position.
    pub(super) fn rebuild_light_map(&mut self) {
        let decorations = decorations(&mut self.ecs);
        let player_pos = self
            .ecs
            .get_resource::<DesignatedPlayer>()
            .and_then(|dp| dp.0)
            .and_then(|e| self.ecs.get::<Position>(e).copied());
        for grid in self.grids.iter_mut() {
            let on_grid: Vec<(Position, u16)> = decorations
                .iter()
                .filter(|(p, _)| p.grid == grid.id)
                .copied()
                .collect();
            let player_here = player_pos.filter(|p| p.grid == grid.id);
            grid.light = compute_light_map(&grid.tile_map, &grid.power, &on_grid, player_here);
        }
    }

    /// Canonical deterministic 64-bit hash of the engine's simulation-relevant
    /// state.
    ///
    /// Computes FNV-1a hash of the RON serialization of `sim_state()`.
    /// This ensures the hash covers all canonical simulation state including
    /// entities, tiles, tile states, input buffer, and tick count.
    ///
    /// Requires mutable access for ECS query creation (does not mutate state).
    pub fn canonical_hash(&mut self) -> u64 {
        const FNV_OFFSET: u64 = 14695981039346656037;
        const FNV_PRIME: u64 = 1099511628211;

        let mut hash: u64 = FNV_OFFSET;

        let feed = |hash: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *hash ^= b as u64;
                *hash = hash.wrapping_mul(FNV_PRIME);
            }
        };

        let sim_state = self.sim_state();
        let ron_bytes = ron::ser::to_string(&sim_state)
            .expect("SimState serialization failed")
            .into_bytes();
        feed(&mut hash, &ron_bytes);

        hash
    }

    /// Returns the canonical simulation state for hashing and saving.
    ///
    /// This includes all entities with PersistId, sorted by id ascending.
    pub fn sim_state(&mut self) -> crate::game::state::SimState {
        use crate::game::state::{EntityRecord, ItemRecord, SimState};
        use crate::game::world::{
            Heading, Item, ItemContainer, MoveSpeed, OpenedDoor, Path, PersistId, Position,
            StepCooldown,
        };

        // Map persist_id -> entity so we can look up the inventory container.
        let id_to_entity: HashMap<u64, bevy_ecs::entity::Entity> = self
            .ecs
            .query::<(Entity, &PersistId)>()
            .iter(&self.ecs)
            .map(|(e, pid)| (pid.0, e))
            .collect();

        // Query all entities with PersistId. Kept at 15 tuple elements to stay
        // within bevy_ecs's `QueryData` tuple arity.
        let mut query = self.ecs.query::<(
            &PersistId,
            Option<&Position>,
            Option<&crate::game::test_room::Player>,
            Option<&crate::game::test_room::Crew>,
            Option<&Item>,
            Option<&Heading>,
            Option<&Path>,
            Option<&MoveSpeed>,
            Option<&StepCooldown>,
            Option<&OpenedDoor>,
            Option<&crate::game::world::CrewRole>,
            Option<&Routine>,
            Option<&crate::game::world::Decoration>,
            Option<&crate::game::construction::ConstructionSite>,
            Option<&WorkingOn>,
        )>();
        let mut entity_records: Vec<_> = query
            .iter(&self.ecs)
            .map(
                |(
                    persist_id,
                    position,
                    player,
                    crew,
                    item,
                    facing,
                    path,
                    move_speed,
                    step_cooldown,
                    opened_door,
                    crew_role,
                    routine,
                    decoration,
                    construction_site,
                    working_on,
                )| {
                    let entity = *id_to_entity
                        .get(&persist_id.0)
                        .expect("every persisted entity has an entity handle");
                    let pos = position.map(|p| (p.grid.0, p.x, p.y));
                    let is_player = player.is_some();
                    let is_crew = crew.is_some();
                    let item_record = item.map(|i| ItemRecord {
                        item_type_id: i.item_type_id,
                        stack_count: i.stack_count,
                        max_stack: i.max_stack,
                    });
                    // Check for inventory
                    let inventory = self.ecs.get::<ItemContainer>(entity).map(|container| {
                        container
                            .inventory
                            .slots
                            .iter()
                            .map(|slot| {
                                slot.map(|i| ItemRecord {
                                    item_type_id: i.item_type_id,
                                    stack_count: i.stack_count,
                                    max_stack: i.max_stack,
                                })
                            })
                            .collect()
                    });
                    let facing_record = facing.copied();
                    let path_record =
                        path.map(|p| p.0.iter().map(|s| (s.grid.0, s.x, s.y)).collect());
                    let move_speed_record = move_speed.map(|m| m.ticks_per_step);
                    let step_cooldown_record = step_cooldown.map(|s| s.0);
                    let opened_door_record = opened_door.map(|o| o.0);
                    let crew_role_record = crew_role.map(|r| r.0 as u8);
                    let routine_record = routine.map(|r| RoutineRecord {
                        def_index: r.def_index,
                        phase: match r.phase {
                            crate::game::routine::Phase::Home => 0,
                            crate::game::routine::Phase::Work => 1,
                        },
                        phase_ticks_left: r.phase_ticks_left,
                        idle_ticks_left: r.idle_ticks_left,
                        replan_ticks_left: r.replan_ticks_left,
                    });
                    let decoration_record = decoration.map(|d| d.kind);
                    let construction_site_record = construction_site.map(|s| s.action.as_u8());
                    let construction_progress_record = construction_site.map(|s| s.progress);
                    let working_on_record = working_on.map(|w| (w.0, w.1));
                    let piloting = self
                        .ecs
                        .get::<crate::game::world::Piloting>(entity)
                        .map(|p| (p.grid.0, p.helm.0, p.helm.1, p.forward, p.strafe, p.turn));
                    let overrides = self
                        .ecs
                        .get::<crate::game::defs::StatOverrides>(entity)
                        .cloned();

                    EntityRecord {
                        id: persist_id.0,
                        position: pos,
                        player: is_player,
                        crew: is_crew,
                        item: item_record,
                        inventory,
                        layer: 0,
                        facing: facing_record,
                        path: path_record,
                        move_speed: move_speed_record,
                        step_cooldown: step_cooldown_record,
                        opened_door: opened_door_record,
                        crew_role: crew_role_record,
                        routine: routine_record,
                        decoration: decoration_record,
                        construction_site: construction_site_record,
                        construction_progress: construction_progress_record,
                        working_on: working_on_record,
                        piloting,
                        overrides,
                    }
                },
            )
            .collect();

        // Sort by id ascending
        entity_records.sort_by_key(|e| e.id);
        let entities = entity_records;

        let grids = self.grids.iter().map(grid_record).collect();

        let next_persist_id = self
            .ecs
            .get_resource::<NextPersistId>()
            .map(|r| r.0)
            .unwrap_or(1);
        let rng_state = self
            .ecs
            .get_resource::<SimRng>()
            .map(|r| r.state())
            .unwrap_or(0);
        let player_id = self
            .player
            .and_then(|e| self.ecs.get::<crate::game::world::PersistId>(e))
            .map(|p| p.0);

        SimState {
            defs: self.defs().clone(),
            tick_count: self.tick_count,
            next_persist_id,
            rng_state,
            player: player_id,
            grids,
            docks: self.grids.docks.links().to_vec(),
            entities,
            input_buffer: self
                .input_buffer
                .iter()
                .map(|c| match c {
                    PlayerCommand::Move(m) => (0, m.dx, m.dy),
                    PlayerCommand::Interact => (1, 0, 0),
                    PlayerCommand::PickUp { item, count } => (2, *item as i16, *count as i16),
                    PlayerCommand::Drop { slot, count } => (3, *slot as i16, *count as i16),
                    PlayerCommand::PlaceSite { action } => (4, action.as_u8() as i16, 0),
                    PlayerCommand::CancelSite => (5, 0, 0),
                    PlayerCommand::Face { dx, dy } => (6, i16::from(*dx), i16::from(*dy)),
                    PlayerCommand::DebugBoardNextGrid => (7, 0, 0),
                    PlayerCommand::Dock => (8, 0, 0),
                    PlayerCommand::Undock => (9, 0, 0),
                    PlayerCommand::Helm {
                        forward,
                        strafe,
                        turn,
                    } => (
                        10,
                        (i16::from(*forward) + 1) * 3 + (i16::from(*strafe) + 1),
                        i16::from(*turn),
                    ),
                    PlayerCommand::LeaveHelm => (11, 0, 0),
                    PlayerCommand::UseTile { dx, dy } => (12, i16::from(*dx), i16::from(*dy)),
                })
                .collect(),
        }
    }

    /// Reconstruct a GameEngine from a SimState.
    ///
    /// This rebuilds the engine exactly from the canonical state, including
    /// entity components, designated player, NextPersistId, tiles, tile states,
    /// command queue, and tick count.
    pub fn from_sim_state(state: &crate::game::state::SimState) -> Self {
        use crate::game::world::{
            CrewRole, Item, ItemContainer, MoveIntent, PersistId, PlayerCommand, Position, Routine,
        };

        let mut grids = Grids::new();
        for record in &state.grids {
            grids.insert(grid_from_record(record));
        }
        grids.docks.set_links(state.docks.clone());

        let schedule = default_schedule();

        let mut ecs = World::new();
        ecs.insert_resource(state.defs.clone());
        ecs.insert_resource(DesignatedPlayer(None));
        ecs.insert_resource(NextPersistId(state.next_persist_id));
        ecs.insert_resource(SimRng::new(state.rng_state));

        let mut player_entity = None;

        for entity_record in &state.entities {
            let (grid, x, y) = entity_record.position.unwrap_or((0, 0, 0));
            let entity = ecs.spawn(Position::new(GridId(grid), x, y)).id();

            // Add PersistId
            ecs.entity_mut(entity).insert(PersistId(entity_record.id));

            // Add Player marker
            if entity_record.player {
                ecs.entity_mut(entity)
                    .insert(crate::game::test_room::Player);
                player_entity = Some(entity);
            }

            // Add Crew marker
            if entity_record.crew {
                ecs.entity_mut(entity).insert(crate::game::test_room::Crew);
            }

            // Add Item
            if let Some(item_record) = &entity_record.item {
                ecs.entity_mut(entity).insert(Item {
                    item_type_id: item_record.item_type_id,
                    stack_count: item_record.stack_count,
                    max_stack: item_record.max_stack,
                });
            }

            // Add Inventory if present
            if let Some(inventory) = &entity_record.inventory {
                let mut item_container = ItemContainer::new(inventory.len());
                for (i, slot) in inventory.iter().enumerate() {
                    if let Some(item_record) = slot {
                        item_container.inventory.slots[i] = Some(Item {
                            item_type_id: item_record.item_type_id,
                            stack_count: item_record.stack_count,
                            max_stack: item_record.max_stack,
                        });
                    }
                }
                ecs.entity_mut(entity).insert(item_container);
            }

            // Add Heading
            if let Some(heading) = entity_record.facing {
                ecs.entity_mut(entity).insert(heading);
            }

            // Add Decoration
            if let Some(overrides) = &entity_record.overrides {
                ecs.entity_mut(entity).insert(overrides.clone());
            }
            if let Some(kind) = entity_record.decoration {
                ecs.entity_mut(entity).insert(Decoration { kind });
            }

            // Add ConstructionSite
            if let Some(action_byte) = entity_record.construction_site {
                let action =
                    SiteAction::from_u8(action_byte).expect("valid construction site action");
                let progress = entity_record.construction_progress.unwrap_or(0);
                ecs.entity_mut(entity)
                    .insert(ConstructionSite { action, progress });
            }

            // Add WorkingOn
            if let Some((x, y)) = entity_record.working_on {
                ecs.entity_mut(entity).insert(WorkingOn(x, y));
            }
            if let Some((grid, hx, hy, forward, strafe, turn)) = entity_record.piloting {
                ecs.entity_mut(entity).insert(crate::game::world::Piloting {
                    grid: GridId(grid),
                    helm: (hx, hy),
                    forward,
                    strafe,
                    turn,
                });
            }

            // Add Path
            if let Some(path) = &entity_record.path {
                let steps = path
                    .iter()
                    .map(|&(g, x, y)| Position::new(GridId(g), x, y))
                    .collect();
                ecs.entity_mut(entity).insert(Path(steps));
            }
            // Add MoveSpeed
            if let Some(ticks_per_step) = entity_record.move_speed {
                ecs.entity_mut(entity).insert(MoveSpeed { ticks_per_step });
            }
            // Add StepCooldown
            if let Some(cooldown) = entity_record.step_cooldown {
                ecs.entity_mut(entity).insert(StepCooldown(cooldown));
            }
            // Add OpenedDoor
            if let Some(opened_door) = entity_record.opened_door {
                ecs.entity_mut(entity).insert(OpenedDoor(opened_door));
            }
            // Add CrewRole
            if let Some(role) = entity_record.crew_role {
                let role = match role {
                    0 => crate::game::routine::CrewRole::Engineer,
                    _ => crate::game::routine::CrewRole::Quartermaster,
                };
                ecs.entity_mut(entity).insert(CrewRole(role));
            }
            // Add Routine
            if let Some(r) = entity_record.routine.as_ref() {
                let phase = match r.phase {
                    0 => crate::game::routine::Phase::Home,
                    _ => crate::game::routine::Phase::Work,
                };
                ecs.entity_mut(entity).insert(Routine {
                    def_index: r.def_index,
                    phase,
                    phase_ticks_left: r.phase_ticks_left,
                    idle_ticks_left: r.idle_ticks_left,
                    replan_ticks_left: r.replan_ticks_left,
                });
            }
        }

        // Set the player entity if found
        if let Some(player) = player_entity {
            ecs.insert_resource(DesignatedPlayer(Some(player)));
        }

        let mut engine = Self {
            grids,
            ecs,
            input_buffer: state
                .input_buffer
                .iter()
                .map(|(cmd, p1, p2)| match cmd {
                    0 => PlayerCommand::Move(MoveIntent::new(*p1, *p2)),
                    1 => PlayerCommand::Interact,
                    2 => PlayerCommand::PickUp {
                        item: *p1 as u64,
                        count: *p2 as u16,
                    },
                    3 => PlayerCommand::Drop {
                        slot: *p1 as u8,
                        count: *p2 as u16,
                    },
                    4 => PlayerCommand::PlaceSite {
                        action: SiteAction::from_u8(*p1 as u8).expect("valid site action"),
                    },
                    5 => PlayerCommand::CancelSite,
                    6 => PlayerCommand::Face {
                        dx: *p1 as i8,
                        dy: *p2 as i8,
                    },
                    7 => PlayerCommand::DebugBoardNextGrid,
                    8 => PlayerCommand::Dock,
                    9 => PlayerCommand::Undock,
                    10 => PlayerCommand::Helm {
                        forward: (*p1 / 3 - 1) as i8,
                        strafe: (*p1 % 3 - 1) as i8,
                        turn: *p2 as i8,
                    },
                    11 => PlayerCommand::LeaveHelm,
                    12 => PlayerCommand::UseTile {
                        dx: *p1 as i8,
                        dy: *p2 as i8,
                    },
                    _ => PlayerCommand::Move(MoveIntent::new(0, 0)),
                })
                .collect(),
            player: player_entity,
            tick_count: state.tick_count,
            schedule,
            debug: false,
        };

        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn from_sim_state_restores_layers_on_a_map_over_65535_tiles() {
        // 300 x 300 = 90000 tiles: indexes past u16::MAX must not wrap.
        let mut engine = GameEngine::new_with_test_room();
        let mut state = engine.sim_state();
        let grid = &mut state.grids[0];
        grid.map_width = 300;
        grid.map_height = 300;
        grid.tiles = vec![1; 300 * 300];
        grid.subfloor = vec![false; 300 * 300];
        grid.underlay = 1;
        let last = 300 * 300 - 1;
        grid.tiles[last] = 8; // Space at (299, 299)
        grid.subfloor[last - 1] = true; // subfloor at (298, 299)
        let restored = GameEngine::from_sim_state(&state);
        let tm = restored.tile_map();
        assert_eq!(tm.underlay(), crate::game::world::Underlay::Space);
        assert_eq!(tm.tile(299, 299), Some(TileKind::Space));
        assert!(tm.has_subfloor(298, 299));
        assert!(!tm.has_subfloor(299, 299));
        assert!(
            !tm.has_subfloor(162, 81),
            "(162, 81) is where a wrapped u16 index lands"
        );
    }

    #[test]
    fn save_load_keeps_machine_state_and_power_status() {
        let mut engine = GameEngine::new_demo_scene();

        // Switch off the machine at (95, 76): place player west of it, facing right.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 76;
            }
            engine.ecs.entity_mut(player).insert(Heading::E);
        }
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(95, 76),
            Some(TileState::Machine { on: false })
        );

        let hash_before = engine.canonical_hash();
        let status_before = engine.power_status().clone();

        let dir = tempdir().unwrap();
        let path = dir.path().join("test_power.ssave");
        save_game(&mut engine, &path).expect("save should succeed");
        let mut loaded = load_game(&path).expect("load should succeed");

        // Machine state intact after load.
        assert_eq!(
            loaded.tile_map().state(95, 76),
            Some(TileState::Machine { on: false })
        );

        // Hash matches after save/load.
        assert_eq!(loaded.canonical_hash(), hash_before);

        // PowerStatus recomputed after load equals the one before saving.
        assert_eq!(loaded.power_status(), &status_before);
    }

    #[test]
    fn power_status_not_in_canonical_hash() {
        // PowerStatus is derived each tick and is not part of SimState, so two
        // engines with identical state hash identically regardless of
        // PowerStatus.
        let mut a = GameEngine::new_demo_scene();
        let mut b = GameEngine::new_demo_scene();
        a.tick();
        b.tick();
        assert_eq!(a.canonical_hash(), b.canonical_hash());
        assert_eq!(a.power_status(), b.power_status());
    }

    #[test]
    fn door_state_changes_hash() {
        let mut a = GameEngine::new_demo_scene();
        let mut b = GameEngine::new_demo_scene();

        // Move player to door position in both
        for engine in [&mut a, &mut b] {
            if let Some(player) = engine.player() {
                if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                    pos.x = 103;
                    pos.y = 92;
                }
            }
        }

        // Open door in a only
        a.enqueue_move(MoveIntent::down());
        a.tick();

        assert_ne!(a.canonical_hash(), b.canonical_hash());
    }

    #[test]
    fn save_load_roundtrip_preserves_door_state() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to door and open it
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Verify door is open
        assert!(!engine.tile_map().is_blocked(103, 93));

        // Save and load
        let state = engine.sim_state();
        let loaded = GameEngine::from_sim_state(&state);

        // Door should still be open
        assert!(!loaded.tile_map().is_blocked(103, 93));
        assert_eq!(
            loaded.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );
    }

    #[test]
    fn save_load_roundtrip_preserves_tile_headings() {
        use crate::game::heading::Heading;
        let mut engine = engine_with_test_room();
        engine
            .tile_map_mut()
            .set_tile(2, 2, TileKind::Machine)
            .unwrap();
        engine.tile_map_mut().set_heading(2, 2, Heading::E).unwrap();
        let state = engine.sim_state();
        assert_eq!(
            state.grids[0].tile_headings.len(),
            1,
            "only the non-default is saved"
        );
        let loaded = GameEngine::from_sim_state(&state);
        assert_eq!(loaded.tile_map().heading(2, 2), Heading::E);
        assert_eq!(loaded.tile_map().headings().len(), 1);
    }

    #[test]
    fn save_load_roundtrip_preserves_facing() {
        let mut engine = engine_with_test_room();

        // Move right to set facing
        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        // Verify facing is right
        let facing = engine
            .player()
            .and_then(|p| engine.ecs.get::<Heading>(p).copied());
        assert_eq!(facing, Some(Heading::E));

        // Save and load
        let state = engine.sim_state();
        let loaded = GameEngine::from_sim_state(&state);

        // Heading should be preserved
        let loaded_facing = loaded
            .player()
            .and_then(|p| loaded.ecs.get::<Heading>(p).copied());
        assert_eq!(loaded_facing, Some(Heading::E));
    }

    #[test]
    fn save_load_roundtrip_preserves_queued_interact() {
        let mut engine = engine_with_test_room();
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.enqueue_move(MoveIntent::right());

        let state = engine.sim_state();
        let loaded = GameEngine::from_sim_state(&state);

        // Queue should be preserved
        assert_eq!(loaded.queued_intents(), 2);
    }

    #[test]
    fn save_load_preserves_inventory_and_dropped_items() {
        let mut engine = GameEngine::new_demo_scene();

        // Move to Wrench and pick it up
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 70;
                pos.y = 90;
            }
        }
        let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: wrench_id,
            count: u16::MAX,
        });
        engine.tick();

        // Drop the Wrench
        engine.enqueue(crate::game::world::PlayerCommand::Drop {
            slot: 0,
            count: u16::MAX,
        });
        engine.tick();

        // Save state
        let state = engine.sim_state();
        let mut loaded = GameEngine::from_sim_state(&state);

        // Verify inventory is empty (we dropped it)
        let inv_empty = loaded
            .player()
            .and_then(|p| loaded.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty, "Inventory should be empty after load");

        // Verify Wrench is on the tile
        let wrench_on_tile = loaded
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&loaded.ecs)
            .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
        assert!(wrench_on_tile, "Wrench should be on tile after load");

        // Hash should match
        assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
    }

    #[test]
    fn save_load_preserves_partial_stack_drop() {
        // Acceptance criteria save/load test: partial drop, save, load, then
        // sim_state() equals the state before the save.
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        // Spawn a Ration x5 on the player's tile.
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");
        engine.enqueue(PlayerCommand::PickUp {
            item: ration_id,
            count: u16::MAX,
        });
        engine.tick();

        // Drop 2 of 5: slot keeps x3, ground gets x2.
        engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 2 });
        engine.tick();

        let state_before = engine.sim_state();
        let mut loaded = GameEngine::from_sim_state(&state_before);
        assert_eq!(engine.sim_state(), loaded.sim_state());
    }

    #[test]
    fn crew_round_trips_through_save_load() {
        let mut engine = GameEngine::new_demo_scene();
        spawn_crew_at(&mut engine, 102, 90);
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        set_crew_path(&mut engine, 102, 90, path);

        // Run 10 ticks.
        for _ in 0..10 {
            engine.tick();
        }
        let hash_10 = engine.canonical_hash();

        // Save and load.
        let path = std::env::temp_dir().join("crew_save_test.ssave");
        crate::launcher::save_system::save_game(&mut engine, &path).expect("save");
        let mut loaded = crate::launcher::save_system::load_game(&path).expect("load");
        let _ = std::fs::remove_file(&path);

        // Run 20 more ticks on the loaded engine.
        for _ in 0..20 {
            loaded.tick();
        }

        // Compare with 30 uninterrupted ticks.
        let mut expected = GameEngine::new_demo_scene();
        spawn_crew_at(&mut expected, 102, 90);
        let path =
            find_path(expected.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        set_crew_path(&mut expected, 102, 90, path);
        for _ in 0..30 {
            expected.tick();
        }

        assert_eq!(
            loaded.canonical_hash(),
            expected.canonical_hash(),
            "save/load mid-walk round-trips correctly"
        );
        // Sanity check: hash changed after 10 ticks (movement happened).
        assert_ne!(
            hash_10,
            expected.canonical_hash(),
            "movement changed the hash"
        );
    }

    /// Test that 1000 ticks + save/load + 2000 ticks equals 3000 ticks (determinism).
    #[test]
    fn crew_save_load_roundtrip_3000_ticks() {
        let mut engine = GameEngine::new_demo_scene();

        // Run 1000 ticks
        for _ in 0..1000 {
            engine.tick();
        }
        let hash_1000 = engine.canonical_hash();

        // Save and load
        let path = std::env::temp_dir().join("crew_routine_3000_test.ssave");
        crate::launcher::save_system::save_game(&mut engine, &path).expect("save");
        let mut loaded = crate::launcher::save_system::load_game(&path).expect("load");
        let _ = std::fs::remove_file(&path);

        // Run 2000 more ticks on loaded engine
        for _ in 0..2000 {
            loaded.tick();
        }
        let hash_loaded = loaded.canonical_hash();

        // Compare with 3000 uninterrupted ticks
        let mut expected = GameEngine::new_demo_scene();
        for _ in 0..3000 {
            expected.tick();
        }
        let hash_3000 = expected.canonical_hash();

        assert_eq!(
            hash_loaded, hash_3000,
            "save/load mid-run should match uninterrupted 3000 ticks"
        );
        // Hash should have changed from 1000 to 3000
        assert_ne!(hash_1000, hash_3000, "hash should change over 2000 ticks");
    }

    #[test]
    fn save_load_mid_site_matches_no_save() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        // Start working, save mid-progress.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        for _ in 0..5 {
            engine.tick();
        }

        let path = std::env::temp_dir().join("mid_site_test.ssave");
        crate::launcher::save_system::save_game(&mut engine, &path).expect("save");
        let mut loaded = crate::launcher::save_system::load_game(&path).expect("load");
        let _ = std::fs::remove_file(&path);

        // Finish working on both.
        for _ in 0..14 {
            engine.tick();
            loaded.tick();
        }
        assert_eq!(
            loaded.canonical_hash(),
            engine.canonical_hash(),
            "save/load mid-site matches"
        );
    }

    #[test]
    fn input_buffer_round_trip_placesite_and_cancelsite() {
        let mut engine = GameEngine::new_with_test_room();
        // Encode PlaceSite (cmd 4) for Wall (action 2) and CancelSite (cmd 5).
        let state = engine.sim_state();
        let mut input = state.input_buffer.clone();
        input.push((4, 2, 0)); // PlaceSite Build(Wall)
        input.push((5, 0, 0)); // CancelSite
        let mut state2 = state;
        state2.input_buffer = input;
        let mut restored = GameEngine::from_sim_state(&state2);
        // Decode back.
        let restored_state = restored.sim_state();
        let cmds: Vec<(u8, i16, i16)> = restored_state.input_buffer;
        assert_eq!(cmds.last(), Some(&(5, 0, 0)));
        assert_eq!(cmds[cmds.len() - 2], (4, 2, 0));
    }

    #[test]
    fn save_load_roundtrip_preserves_queued_face() {
        let mut engine = GameEngine::new_with_test_room();
        engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
        let state = engine.sim_state();
        let mut loaded = GameEngine::from_sim_state(&state);
        assert_eq!(loaded.queued_intents(), 1);
        loaded.tick();
        assert_eq!(loaded.player_facing(), Some(Heading::W));
    }

    #[test]
    fn save_load_keeps_every_grid() {
        let mut engine = GameEngine::new_with_test_room();
        let ship = add_second_grid(&mut engine);
        let _ = engine
            .grids
            .get_mut(ship)
            .unwrap()
            .tile_map
            .set_tile(2, 3, TileKind::Wall);
        let _ = engine.spawn_with_id((
            Position::new(ship, 1, 2),
            crate::game::world::Decoration { kind: 1 },
        ));
        engine.tick();

        let mut loaded = GameEngine::from_sim_state(&engine.sim_state());
        assert_eq!(loaded.grids.len(), 2);
        let (a, b) = (
            engine.grids.get(ship).unwrap(),
            loaded.grids.get(ship).unwrap(),
        );
        assert_eq!(b.transform, a.transform);
        assert!(!b.anchored);
        assert!(loaded.grids.primary().anchored);
        assert_eq!(b.tile_map.tile(2, 3), Some(TileKind::Wall));
        assert_eq!(b.power.powered, a.power.powered, "power rebuilt on load");
        let reactor_at = loaded
            .ecs
            .query::<(&Position, &crate::game::world::Decoration)>()
            .iter(&loaded.ecs)
            .map(|(p, _)| *p)
            .next();
        assert_eq!(reactor_at, Some(Position::new(ship, 1, 2)));
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        for _ in 0..20 {
            engine.tick();
            loaded.tick();
        }
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    }
}
