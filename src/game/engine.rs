//! Core simulation engine: discrete ticks, buffered input, deterministic
//! single-threaded execution (AGENTS.md Rule #1, #2).
//!
//! Fixed system order per tick: dequeue exactly one `PlayerCommand` -> resolve
//! movement/interaction against the tile map -> physics -> entity -> world.
//! No delta time, no rendering, no parallelism (yet; parallelizable flag
//! reserved for future Phase 2+).

use std::collections::HashMap;
use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::demo_scene::setup_demo_scene;
use super::spawn_with_id;
use super::test_room::setup_test_room;
use crate::game::atmosphere::{
    atmosphere_step_covered, exchange_across, Atmosphere, ATMOS_TICK_INTERVAL, GAS_COUNT,
};
use crate::game::construction::{
    apply_build, build_blocks, deconstruct, site_options, structure_cost, ConstructionSite,
    SiteAction, SITE_WORK_TICKS,
};
use crate::game::grid::{Grid, GridId, GridTransform, Grids};
use crate::game::lighting::{compute_light_map, LightMap, LightSystem};
use crate::game::power::PowerStatus;
use crate::game::rng::SimRng;
use crate::game::state::RoutineRecord;
use crate::game::world::{
    discriminant_to_tile, Decoration, Facing, Item, ItemContainer, MoveIntent, MoveSpeed,
    OpenedDoor, Path, PlayerCommand, Position, Routine, StepCooldown, TileKind, TileMap, TileState,
    Underlay, WorkingOn,
};

/// Sprite IDs for entity types, matching the registration order in
/// `src/main.rs::load_graphics_assets` and `SpriteRenderer::register_default_sprites`
/// (player=2, crew=3, item=4, reactor=5, wrench=6, ration=7, battery=8,
/// engineer=9, quartermaster=10).
///
/// Tiles are no longer drawn as entity sprites: they use [`TileVisual`]
/// sprites loaded by [`crate::render::graphics::tilemap_renderer::TilemapRenderer::load_tile_sprites`].
pub const PLAYER_SPRITE: u32 = 2;
pub const CREW_SPRITE: u32 = 3;
pub const ITEM_SPRITE: u32 = 4;
pub const REACTOR_SPRITE: u32 = 5;
pub const WRENCH_SPRITE: u32 = 6;
pub const RATION_SPRITE: u32 = 7;
pub const BATTERY_SPRITE: u32 = 8;
pub const ENGINEER_SPRITE: u32 = 9;
pub const QUARTERMASTER_SPRITE: u32 = 10;
/// Sprite IDs for the construction materials added in #121, following the
/// existing item sprite ids (wrench=6, ration=7, battery=8).
pub const STEEL_SHEET_SPRITE: u32 = 11;
pub const CABLE_COIL_SPRITE: u32 = 12;
pub const MACHINE_PARTS_SPRITE: u32 = 13;

/// Returns the sprite ID for an item of the given type.
/// Wrench (1), ration (2) and battery (3) get dedicated sprites; anything
/// else falls back to the generic `ITEM_SPRITE`.
pub fn item_sprite(item_type_id: u16) -> u32 {
    match item_type_id {
        1 => WRENCH_SPRITE,
        2 => RATION_SPRITE,
        3 => BATTERY_SPRITE,
        4 => STEEL_SHEET_SPRITE,
        5 => CABLE_COIL_SPRITE,
        6 => MACHINE_PARTS_SPRITE,
        _ => ITEM_SPRITE,
    }
}

/// Resource holding the entity designated as the player for movement.
/// Written by `GameEngine::set_player()`, read by `MovementSystem`.
/// This avoids querying for the `Player` marker component, which could
/// match multiple entities (only one should move per tick).
#[derive(Resource, Default, Debug)]
pub struct DesignatedPlayer(pub Option<Entity>);

/// Resource tracking the next PersistId to assign.
/// Starts at 1 and increments on each spawn.
#[derive(Resource, Default, Debug)]
pub struct NextPersistId(pub u64);

/// Condition under which a system runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunCondition {
    /// Run every tick (default).
    #[default]
    EveryTick,
    /// Run every N ticks.
    FixedInterval(u64),
    /// Run only when explicitly triggered (reserved for future).
    EventDriven,
}

/// Configuration for a registered system.
#[derive(Debug, Clone)]
pub struct SystemConfig {
    /// When the system should run.
    pub run_condition: RunCondition,
    /// If true, system may be executed in parallel with other
    /// `parallelizable=true` systems in the same phase.
    /// Phase 1: always false (single-threaded).
    pub parallelizable: bool,
    /// Optional phase name for grouping parallel systems.
    /// Systems with the same phase name and `parallelizable=true`
    /// may be batched together in the future.
    pub phase: Option<String>,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self {
            run_condition: RunCondition::EveryTick,
            parallelizable: false,
            phase: None,
        }
    }
}

/// A trait for tick systems to implement, allowing registration in a fixed order.
/// Systems receive mutable access to the ECS world and the tile map, and the
/// current tick count for deterministic behavior.
pub trait TickSystem: Send + Sync {
    /// Run the system for one tick.
    ///
    /// # Arguments
    /// * `world` - Mutable ECS world with components.
    /// * `grids` - Every grid (station or ship): tiles and per-grid state.
    ///   A system that works on tiles loops over the grids, or uses the grid
    ///   of the entity it acts for.
    /// * `tick` - Current tick count (for `RunCondition::FixedInterval`).
    /// * `input_buffer` - Mutable reference to the input command queue.
    ///   Systems that consume input should pop from this.
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    );
}

/// Internal registry entry for a registered system.
struct RegisteredSystem {
    #[allow(dead_code)]
    name: String,
    system: Box<dyn TickSystem>,
    config: SystemConfig,
    /// Internal counter for FixedInterval.
    interval_counter: u64,
}

/// System phase: sequential or parallel batch.
enum SystemPhase {
    /// Systems run sequentially in order.
    Sequential(Vec<RegisteredSystem>),
    /// Systems run in parallel (future); for now run sequentially but flagged.
    Parallel(Vec<RegisteredSystem>),
}

/// Fixed-order system schedule with dynamic registration and per-system config.
/// Systems are executed in registration order within each phase.
/// Phase 1: all systems sequential; parallel execution reserved for Phase 2+.
pub struct SystemSchedule {
    phases: Vec<SystemPhase>,
}

impl SystemSchedule {
    /// Create a new empty schedule.
    pub fn new() -> Self {
        Self { phases: vec![] }
    }

    /// Register a system with the given name and config.
    ///
    /// Systems are appended to the last phase (or a new sequential phase if none).
    /// Returns the index of the registered system.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        system: Box<dyn TickSystem>,
        config: SystemConfig,
    ) -> usize {
        let name = name.into();

        // Extract config fields before moving config into RegisteredSystem
        let is_parallelizable = config.parallelizable;
        let phase_name = config.phase.clone();

        let registered = RegisteredSystem {
            name,
            system,
            config,
            interval_counter: 0,
        };

        // If config has a phase name and parallelizable, try to find or create parallel phase
        if is_parallelizable {
            if let Some(phase_name) = &phase_name {
                // Find existing parallel phase with same name
                for phase in &mut self.phases {
                    if let SystemPhase::Parallel(v) = phase {
                        let found = v.first().and_then(|r| r.config.phase.as_deref());
                        let target: Option<&str> = Some(phase_name.as_str());
                        if found == target {
                            v.push(registered);
                            return v.len() - 1;
                        }
                    }
                }
                // Create new parallel phase
                self.phases.push(SystemPhase::Parallel(vec![registered]));
                return 0;
            }
        }

        // Default: append to last sequential phase or create new
        if let Some(SystemPhase::Sequential(v)) = self.phases.last_mut() {
            v.push(registered);
            v.len() - 1
        } else {
            self.phases.push(SystemPhase::Sequential(vec![registered]));
            0
        }
    }

    /// Execute all systems in order, respecting run conditions.
    pub fn run_all(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        for phase in &mut self.phases {
            match phase {
                SystemPhase::Sequential(systems) => {
                    for sys in systems {
                        if Self::should_run(sys, tick) {
                            sys.system.run(world, grids, tick, input_buffer);
                        }
                    }
                }
                SystemPhase::Parallel(systems) => {
                    // Phase 1: run sequentially but flagged for future parallelism
                    for sys in systems {
                        if Self::should_run(sys, tick) {
                            sys.system.run(world, grids, tick, input_buffer);
                        }
                    }
                }
            }
        }
    }

    fn should_run(sys: &mut RegisteredSystem, _tick: u64) -> bool {
        match sys.config.run_condition {
            RunCondition::EveryTick => true,
            RunCondition::FixedInterval(n) => {
                sys.interval_counter += 1;
                if sys.interval_counter >= n {
                    sys.interval_counter = 0;
                    true
                } else {
                    false
                }
            }
            RunCondition::EventDriven => false, // Reserved for future
        }
    }
}

impl Default for SystemSchedule {
    fn default() -> Self {
        Self::new()
    }
}

/// No-op physics system (placeholder for Phase 2+).
pub struct PhysicsSystem;
impl TickSystem for PhysicsSystem {
    fn run(
        &mut self,
        _world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
    }
}

/// No-op entity system (placeholder for Phase 2+).
pub struct EntitySystem;
impl TickSystem for EntitySystem {
    fn run(
        &mut self,
        _world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
    }
}

/// No-op world system (placeholder for Phase 2+).
pub struct WorldSystem;
impl TickSystem for WorldSystem {
    fn run(
        &mut self,
        _world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
    }
}

/// Atmosphere system: runs the atmosphere simulation step.
///
/// Registered with `RunCondition::FixedInterval(ATMOS_TICK_INTERVAL)` so it
/// runs every N ticks. The interval slows flow per game tick because the
/// flow per step is fixed.
pub struct AtmosphereSystem;
impl TickSystem for AtmosphereSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let _ = world;
        // Each grid on its own; a docked port's outside side doesn't leak.
        let covered: Vec<_> = grids
            .iter()
            .map(|g| grids.docks.covered_ports(g.id))
            .collect();
        for (grid, covered) in grids.iter_mut().zip(&covered) {
            atmosphere_step_covered(&mut grid.atmos, &grid.tile_map, covered);
        }
        // Then air and heat cross each dock, between the two port tiles.
        let links = grids.docks.links().to_vec();
        for link in links {
            if let Some((p, c)) = grids.pair_mut(link.parent.grid, link.child.grid) {
                exchange_across(
                    &mut p.atmos,
                    &p.tile_map,
                    link.parent.tile,
                    &mut c.atmos,
                    &c.tile_map,
                    link.child.tile,
                );
            }
        }
    }
}

/// Face system: processes `PlayerCommand::Face`, turning the player in place.
///
/// Runs first each tick, so a turn followed by a move or an action in the
/// queue both happen in the same tick. A direction that isn't one of the four
/// unit directions is ignored. Turning away from the tile the player is
/// working on stops the work (`WorkingOn` is removed; the site keeps its
/// progress), the same as moving. Turning to the direction already faced
/// changes nothing.
pub struct FaceSystem;
impl TickSystem for FaceSystem {
    fn run(
        &mut self,
        world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let (dx, dy) = match input_buffer.front() {
            Some(PlayerCommand::Face { dx, dy }) => (*dx, *dy),
            _ => return,
        };
        input_buffer.pop_front();
        if !matches!((dx, dy), (0, 1) | (0, -1) | (1, 0) | (-1, 0)) {
            return;
        }
        let Some(player_entity) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
            return;
        };
        if let Some(mut facing) = world.get_mut::<Facing>(player_entity) {
            facing.0 = dx;
            facing.1 = dy;
        }
        // Stop work on a tile the player no longer faces.
        let pos = world.get::<Position>(player_entity).copied();
        let working_on = world.get::<WorkingOn>(player_entity).copied();
        if let (Some(pos), Some(work)) = (pos, working_on) {
            let faced = (
                i32::from(pos.x) + i32::from(dx),
                i32::from(pos.y) + i32::from(dy),
            );
            if faced != (i32::from(work.0), i32::from(work.1)) {
                world.entity_mut(player_entity).remove::<WorkingOn>();
            }
        }
    }
}

/// Movement system: processes `PlayerCommand::Move` intents.
///
/// Target must be in bounds and not a blocking tile; otherwise the intent is
/// silently dropped. If the target is a closed Door, it opens instead of moving.
/// If the target is a sealed Airlock, nothing happens. In all cases, the
/// player's `Facing` is updated to the move direction.
/// Pops exactly one command per tick from the input buffer.
pub struct MovementSystem;
impl TickSystem for MovementSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = match input_buffer.pop_front() {
            Some(PlayerCommand::Move(intent)) => intent,
            Some(other) => {
                // Push back non-move commands for other systems
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        // Any move command interrupts work on a site; progress is kept.
        let designated_player = world.get_resource::<DesignatedPlayer>();
        if let Some(designated_player) = designated_player {
            if let Some(player_entity) = designated_player.0 {
                let _ = world.entity_mut(player_entity).remove::<WorkingOn>();
            }
        }

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        // Update facing to move direction (even if blocked)
        if let Some(mut facing) = world.get_mut::<Facing>(player_entity) {
            facing.0 = command.dx as i8;
            facing.1 = command.dy as i8;
        }

        // Stepping out of a docked port crosses to the port on the other
        // grid, when that one is open.
        let Some(here) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        if let Some((there, dir)) = grids
            .docks
            .step_across(here, (command.dx as i8, command.dy as i8))
        {
            let open = grids
                .get(there.grid)
                .map(|g| !g.tile_map.is_blocked(there.x, there.y))
                .unwrap_or(false);
            if open {
                world.entity_mut(player_entity).insert(there);
                if let Some(mut facing) = world.get_mut::<Facing>(player_entity) {
                    *facing = Facing(dir.0, dir.1);
                }
            }
            return;
        }

        // Get the player's Position and apply movement.
        let Some(mut pos) = world.get_mut::<Position>(player_entity) else {
            return;
        };
        let Some(grid) = grids.get_mut(pos.grid) else {
            return;
        };
        Self::apply_movement(&mut grid.tile_map, &mut pos, command);
    }
}

impl MovementSystem {
    fn apply_movement(tile_map: &mut TileMap, pos: &mut Position, intent: MoveIntent) {
        let (x, y) = (pos.x, pos.y);
        let target = (
            i32::from(x) + i32::from(intent.dx),
            i32::from(y) + i32::from(intent.dy),
        );
        let (tx, ty) = (u16::try_from(target.0).ok(), u16::try_from(target.1).ok());
        let (tx, ty) = match (tx, ty) {
            (Some(tx), Some(ty)) => (tx, ty),
            _ => return, // out of bounds
        };

        // Check if target is blocked
        let blocked = tile_map.is_blocked(tx, ty);
        if blocked {
            // If it's a closed door, open it instead of moving
            if let (Some(TileKind::Door), Some(TileState::Door { open: false })) =
                (tile_map.tile(tx, ty), tile_map.state(tx, ty))
            {
                let _ = tile_map.set_state(tx, ty, TileState::Door { open: true });
            }
            // Airlock stays sealed, wall stays wall
            return;
        }

        // Valid move - update position (on the same grid)
        pos.x = tx;
        pos.y = ty;
    }
}

/// Crew movement system: crew follow their `Path` one step every
/// `MoveSpeed::ticks_per_step` ticks, opening closed doors in their way and
/// closing doors they opened once they're past. Runs after the player's
/// movement/interact/item systems.
pub struct CrewMoveSystem;

impl TickSystem for CrewMoveSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        // Collect crew in ascending PersistId order; never rely on query order.
        let mut crew: Vec<(u64, Entity)> = Vec::new();
        let mut query = world.query::<(Entity, &crate::game::world::PersistId)>();
        for (entity, persist_id) in query.iter(world) {
            if world.get::<crate::game::test_room::Crew>(entity).is_some() {
                crew.push((persist_id.0, entity));
            }
        }
        crew.sort_by_key(|(id, _)| *id);

        for (_persist_id, entity) in crew {
            // Gather all reads into locals first (no &mut world held across
            // other world accesses).
            let mut cooldown = world.get::<StepCooldown>(entity).map(|c| c.0).unwrap_or(0);

            // 1. Cooldown: decrement and do nothing else this tick.
            if cooldown > 0 {
                cooldown -= 1;
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                continue;
            }

            let opened_door = world.get::<OpenedDoor>(entity).and_then(|o| o.0);
            // A crew member walks the tiles of its own grid.
            let Some(here) = world.get::<Position>(entity).copied() else {
                continue;
            };
            let grid_id = here.grid;
            let Some(grid) = grids.get_mut(grid_id) else {
                continue;
            };
            let tile_map = &mut grid.tile_map;
            let crew_pos = Some(here.xy());
            let path = world.get::<Path>(entity).map(|p| p.0.clone());
            let move_speed = world
                .get::<MoveSpeed>(entity)
                .map(|m| m.ticks_per_step)
                .unwrap_or(0);

            // 2. Close behind: if OpenedDoor is Some(d), crew not on d, and no
            // entity stands on d: close it, clear OpenedDoor, set cooldown,
            // stop for this tick.
            // Don't close if the crew's next step is onto the door (it opened
            // it and needs to move through).
            if let Some(door) = opened_door {
                let crew_on_door = crew_pos.map(|(x, y)| (x, y) == door).unwrap_or(false);
                let next_step_is_door = path
                    .as_ref()
                    .map(|p| p.first() == Some(&Position::new(grid_id, door.0, door.1)))
                    .unwrap_or(false);
                if !crew_on_door && !next_step_is_door {
                    let entity_on_door = world
                        .query::<(Entity, &Position)>()
                        .iter(world)
                        .any(|(_, p)| p.is_at(grid_id, door.0, door.1));
                    if !entity_on_door {
                        let _ = tile_map.set_state(door.0, door.1, TileState::Door { open: false });
                        if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
                            od.0 = None;
                        }
                        cooldown = move_speed.saturating_sub(1);
                        if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                            c.0 = cooldown;
                        }
                        continue;
                    }
                }
            }

            // 3. Empty path: nothing to do.
            let Some(path) = path else { continue };
            if path.is_empty() {
                continue;
            }

            let next = path[0];

            // A step onto another grid crosses a dock: allowed only from a
            // docked port to the port across from it, when that one is open.
            if next.grid != grid_id {
                let link_side = grids
                    .docks
                    .link_at(here)
                    .and_then(|l| l.sides(grid_id))
                    .filter(|(_, there)| there.position() == next);
                let enterable = grids
                    .get(next.grid)
                    .map(|g| crate::game::pathfinding::crew_can_enter(&g.tile_map, next.x, next.y))
                    .unwrap_or(false);
                match link_side {
                    Some((port, _)) if enterable => {
                        if let Some(mut f) = world.get_mut::<Facing>(entity) {
                            *f = Facing(port.normal.0, port.normal.1);
                        }
                        if let Some(mut pos) = world.get_mut::<Position>(entity) {
                            *pos = next;
                        }
                        let mut new_path = path;
                        new_path.remove(0);
                        if let Some(mut p) = world.get_mut::<Path>(entity) {
                            p.0 = new_path;
                        }
                        // A door it opened stays open: it is on the grid
                        // left behind.
                        if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
                            od.0 = None;
                        }
                    }
                    _ => {
                        if let Some(mut p) = world.get_mut::<Path>(entity) {
                            p.0.clear();
                        }
                    }
                }
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                continue;
            }
            let next = next.xy();

            // Set facing toward next.
            let crew_pos = here.xy();
            if let Some(mut f) = world.get_mut::<Facing>(entity) {
                let dx = i32::from(next.0) - i32::from(crew_pos.0);
                let dy = i32::from(next.1) - i32::from(crew_pos.1);
                *f = if dx.abs() > dy.abs() {
                    if dx > 0 {
                        Facing::right()
                    } else {
                        Facing::left()
                    }
                } else {
                    if dy > 0 {
                        Facing::down()
                    } else {
                        Facing::up()
                    }
                };
            }

            // Closed Door: open it, set OpenedDoor (only if None), set cooldown,
            // stop. Don't move.
            if let (Some(TileKind::Door), Some(TileState::Door { open: false })) = (
                tile_map.tile(next.0, next.1),
                tile_map.state(next.0, next.1),
            ) {
                if world.get::<OpenedDoor>(entity).and_then(|o| o.0).is_none() {
                    if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
                        od.0 = Some(next);
                    }
                }
                let _ = tile_map.set_state(next.0, next.1, TileState::Door { open: true });
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                continue;
            }

            // Not passable: clear path.
            if !crate::game::pathfinding::crew_can_enter(tile_map, next.0, next.1) {
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0.clear();
                }
                continue;
            }

            // Must be adjacent (4-neighbor); corrupt path -> clear.
            if next.0.abs_diff(crew_pos.0) + next.1.abs_diff(crew_pos.1) != 1 {
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0.clear();
                }
                continue;
            }

            // Move to next, remove from path, set cooldown.
            if let Some(mut pos) = world.get_mut::<Position>(entity) {
                pos.x = next.0;
                pos.y = next.1;
            }
            let mut new_path = path;
            new_path.remove(0);
            if let Some(mut p) = world.get_mut::<Path>(entity) {
                p.0 = new_path;
            }
            cooldown = move_speed.saturating_sub(1);
            if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                c.0 = cooldown;
            }
        }
    }
}

/// Crew planning system: gives crew members paths to follow based on their
/// shift routine. Runs before CrewMoveSystem so crew always have a current
/// path to execute.
///
/// Each tick, for each crew member with a Routine:
/// 1. Decrement phase_ticks_left. When it reaches 0, flip phase, reset to
///    SHIFT_TICKS, clear Path.
/// 2. If replan_ticks_left > 0, decrement and skip.
/// 3. If Path is empty:
///    - Not at current phase's spot (and not within WANDER_RADIUS inside the
///      phase's room): run find_path. If Some(p) and non-empty, set Path.
///      If None, set replan_ticks_left = REPLAN_DELAY_TICKS.
///    - At or near spot: decrement idle_ticks_left. When 0, pick a wander
///      target with SimRng, path to it, reset idle_ticks_left.
pub struct CrewPlanSystem;

impl TickSystem for CrewPlanSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        // Collect crew in ascending PersistId order.
        let mut crew: Vec<(u64, Entity)> = Vec::new();
        let mut query = world.query::<(Entity, &crate::game::world::PersistId)>();
        for (entity, persist_id) in query.iter(world) {
            if world.get::<crate::game::test_room::Crew>(entity).is_some() {
                crew.push((persist_id.0, entity));
            }
        }
        crew.sort_by_key(|(id, _)| *id);

        for (_persist_id, entity) in crew {
            // Read routine into locals to avoid holding &mut world across accesses.
            let mut routine = match world.get::<Routine>(entity).cloned() {
                Some(r) => r,
                None => continue,
            };

            // 1. Decrement phase_ticks_left. When it reaches 0, flip phase.
            // On phase flip, clear Path immediately so they plan route to new spot this tick.
            if routine.phase_ticks_left > 0 {
                routine.phase_ticks_left -= 1;
            }
            if routine.phase_ticks_left == 0 {
                routine.phase = match routine.phase {
                    crate::game::routine::Phase::Home => crate::game::routine::Phase::Work,
                    crate::game::routine::Phase::Work => crate::game::routine::Phase::Home,
                };
                routine.phase_ticks_left = crate::game::routine::SHIFT_TICKS;
                // Clear Path immediately on phase flip so they plan new route this tick.
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0.clear();
                }
            }

            // 2. Replan delay.
            if routine.replan_ticks_left > 0 {
                routine.replan_ticks_left -= 1;
                // Write back and continue.
                if let Some(mut r) = world.get_mut::<Routine>(entity) {
                    *r = routine.clone();
                }
                continue;
            }

            // 3. If Path is empty, plan.
            let path_empty = world
                .get::<Path>(entity)
                .map(|p| p.0.is_empty())
                .unwrap_or(true);
            if !path_empty {
                // Write back routine (phase_ticks_left was decremented) and continue.
                if let Some(mut r) = world.get_mut::<Routine>(entity) {
                    *r = routine.clone();
                }
                continue;
            }

            let routine_def = &crate::game::routine::DEMO_ROUTINES[routine.def_index as usize];
            let spot = crate::game::routine::routine_spot(routine_def, routine.phase);
            let room = crate::game::routine::routine_room(routine_def, routine.phase);
            let Some(here) = world.get::<Position>(entity).copied() else {
                continue;
            };
            let grids: &Grids = grids;
            let Some(grid) = grids.get(here.grid) else {
                continue;
            };
            let tile_map = &grid.tile_map;
            let crew_pos = Some(here.xy());
            // Routine spots and rooms are on the station (the primary grid).
            let on_station = here.grid == GridId::PRIMARY;

            // Check if at or near the spot (within WANDER_RADIUS inside the room).
            let at_spot = crew_pos.map(|(x, y)| {
                on_station && {
                    let dx = x as i32 - spot.0 as i32;
                    let dy = y as i32 - spot.1 as i32;
                    dx.abs() + dy.abs() == 0
                        || (dx.abs() + dy.abs() <= crate::game::routine::WANDER_RADIUS as i32
                            && x >= room.min.0
                            && x <= room.max.0
                            && y >= room.min.1
                            && y <= room.max.1)
                }
            });

            match at_spot {
                Some(true) => {
                    // At or near spot: idle, then wander.
                    if routine.idle_ticks_left > 0 {
                        routine.idle_ticks_left -= 1;
                        // Write back and continue.
                        if let Some(mut r) = world.get_mut::<Routine>(entity) {
                            *r = routine.clone();
                        }
                        continue;
                    }
                    // Pick a wander target using SimRng (borrowed briefly).
                    let target = {
                        let mut rng = world.get_resource_mut::<SimRng>().unwrap();
                        crate::game::routine::pick_wander_target(&mut rng, room, tile_map, spot)
                    };
                    if let Some(target) = target {
                        let target = Position::new(GridId::PRIMARY, target.0, target.1);
                        if let Some(path) =
                            crate::game::pathfinding::find_path_across(grids, here, target)
                        {
                            if !path.is_empty() {
                                if let Some(mut p) = world.get_mut::<Path>(entity) {
                                    p.0 = path;
                                }
                            }
                            routine.idle_ticks_left = rng_range(
                                world,
                                crate::game::routine::WANDER_MIN_TICKS,
                                crate::game::routine::WANDER_MAX_TICKS,
                            );
                        }
                    } else {
                        // Wander target rejected (outside room or not enterable): still reset idle_ticks_left
                        // so we don't retry every tick and burn RNG.
                        routine.idle_ticks_left = rng_range(
                            world,
                            crate::game::routine::WANDER_MIN_TICKS,
                            crate::game::routine::WANDER_MAX_TICKS,
                        );
                    }
                    // Write back routine.
                    if let Some(mut r) = world.get_mut::<Routine>(entity) {
                        *r = routine.clone();
                    }
                }
                Some(false) | None => {
                    // Not at spot: path to it.
                    if crew_pos.is_some() {
                        let goal = Position::new(GridId::PRIMARY, spot.0, spot.1);
                        if let Some(path) =
                            crate::game::pathfinding::find_path_across(grids, here, goal)
                        {
                            if !path.is_empty() {
                                if let Some(mut p) = world.get_mut::<Path>(entity) {
                                    p.0 = path;
                                }
                            } else {
                                routine.replan_ticks_left =
                                    crate::game::routine::REPLAN_DELAY_TICKS;
                            }
                        } else {
                            routine.replan_ticks_left = crate::game::routine::REPLAN_DELAY_TICKS;
                        }
                    }
                    // Write back routine.
                    if let Some(mut r) = world.get_mut::<Routine>(entity) {
                        *r = routine.clone();
                    }
                }
            }
        }
    }
}

/// Draw a range value from SimRng (brief mutable borrow).
fn rng_range(world: &mut World, lo: u32, hi_inclusive: u32) -> u32 {
    world
        .get_resource_mut::<SimRng>()
        .unwrap()
        .range(lo, hi_inclusive)
}

/// Interaction system: processes `PlayerCommand::Interact`.
///
/// Looks at the tile at player position + facing:
/// - Door: toggles open/closed (cannot close if entity on tile)
/// - Airlock: toggles sealed/unsealed (cannot seal if entity on tile)
/// - Other: no effect
pub struct InteractSystem;
impl TickSystem for InteractSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        match input_buffer.pop_front() {
            Some(PlayerCommand::Interact) => (),
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Facing>(player_entity).copied() else {
            return;
        };

        // The faced tile; out of a docked port, the port across the dock.
        let Some(target) = grids.docks.neighbour(player_pos, (facing.0, facing.1)) else {
            return; // out of bounds
        };
        let (tx, ty) = target.xy();
        let gid = target.grid;
        let Some(grid) = grids.get_mut(gid) else {
            return;
        };
        let tile_map = &mut grid.tile_map;

        let Some(tile_kind) = tile_map.tile(tx, ty) else {
            return;
        };

        // If there's a construction site on the faced tile, work on it
        // instead of toggling a door or machine.
        // (Work happens on the player's own grid only.)
        let site_on_tile = gid == player_pos.grid
            && world
                .query::<(&Position, &ConstructionSite)>()
                .iter(world)
                .any(|(pos, _)| pos.is_at(gid, tx, ty));
        if site_on_tile {
            world.entity_mut(player_entity).insert(WorkingOn(tx, ty));
            return;
        }

        let Some(mut state) = tile_map.state(tx, ty) else {
            // No state: a Machine with no state counts as on, so E switches
            // it off. Other tile kinds do nothing.
            if tile_kind == TileKind::Machine {
                let _ = tile_map.set_state(tx, ty, TileState::Machine { on: false });
            }
            return;
        };

        // Check if there's an entity on the target tile
        let mut entity_on_tile = false;
        let mut query = world.query::<(Entity, &Position)>();
        for (_entity, pos) in query.iter(world) {
            if pos.is_at(gid, tx, ty) {
                entity_on_tile = true;
                break;
            }
        }

        match tile_kind {
            TileKind::Door => {
                if let TileState::Door { open } = state {
                    if open {
                        // Try to close - fail if entity on tile
                        if !entity_on_tile {
                            state = TileState::Door { open: false };
                            let _ = tile_map.set_state(tx, ty, state);
                        }
                    } else {
                        // Open the door
                        state = TileState::Door { open: true };
                        let _ = tile_map.set_state(tx, ty, state);
                    }
                }
            }
            TileKind::Airlock => {
                if let TileState::Airlock { sealed } = state {
                    // Toggle sealed state
                    let new_sealed = !sealed;
                    // Cannot seal if entity on tile
                    if new_sealed && entity_on_tile {
                        return;
                    }
                    state = TileState::Airlock { sealed: new_sealed };
                    let _ = tile_map.set_state(tx, ty, state);
                }
            }
            TileKind::Machine => {
                let new_on = match state {
                    TileState::Machine { on } => !on,
                    _ => false,
                };
                let _ = tile_map.set_state(tx, ty, TileState::Machine { on: new_on });
            }
            _ => {}
        }
    }
}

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

/// Item system: processes `PlayerCommand::PickUp` and `PlayerCommand::Drop`.
///
/// PickUp { item, count }: Takes `n = min(count, stack_count, space)` items of
///     the item entity with `PersistId` == `item` on the player's tile.
///     `count == 0`, a missing id, or an item on another tile → nothing.
///     If `n == stack_count`, despawns the entity; otherwise reduces its
///     `stack_count` by `n`. `space` comes from `Inventory::space_for`.
///
/// Drop(slot): If slot has item, empties slot and spawns whole stack as new
///             item entity at player position with new PersistId.
pub struct ItemSystem;
impl TickSystem for ItemSystem {
    fn run(
        &mut self,
        world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = match input_buffer.pop_front() {
            Some(cmd @ PlayerCommand::PickUp { .. }) => cmd,
            Some(cmd @ PlayerCommand::Drop { .. }) => cmd,
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };

        match command {
            PlayerCommand::PickUp { item, count } => {
                if count == 0 {
                    return;
                }
                // Find the item entity with the given PersistId on the player's tile.
                let mut query =
                    world.query::<(Entity, &Position, &Item, &crate::game::world::PersistId)>();
                let Some((item_entity, item)) =
                    query
                        .iter(world)
                        .find_map(|(entity, pos, item_comp, persist_id)| {
                            if persist_id.0 == item && *pos == player_pos {
                                Some((entity, *item_comp))
                            } else {
                                None
                            }
                        })
                else {
                    return; // wrong id, or item on another tile
                };

                // Compute how much fits in the player's inventory.
                let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                let Some(inventory) = inventory_mut.as_deref_mut() else {
                    return;
                };
                let space = inventory
                    .inventory
                    .space_for(item.item_type_id, item.max_stack);
                let take = count.min(item.stack_count).min(space);
                if take == 0 {
                    return; // no room at all
                }

                // Add the taken items to the inventory.
                let taken = Item::new(item.item_type_id, take, item.max_stack);
                let leftover = inventory.inventory.add_item(taken);
                debug_assert!(leftover.is_none(), "space_for should guarantee fit");

                if take == item.stack_count {
                    // Took the whole stack: despawn the entity.
                    world.despawn(item_entity);
                } else {
                    // Partial take: reduce the entity's stack_count.
                    if let Some(mut item_comp) = world.get_mut::<Item>(item_entity) {
                        item_comp.stack_count -= take;
                    }
                }
            }
            PlayerCommand::Drop { slot, count } => {
                if count == 0 {
                    return;
                }
                // Take the item and compute the split inside a block so the
                // inventory borrow is released before we borrow `world` again.
                let (keep_count, drop_count, item) = {
                    let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                    let Some(inventory) = inventory_mut.as_deref_mut() else {
                        return;
                    };
                    if slot as usize >= inventory.inventory.capacity {
                        return;
                    }
                    let Some(item) = inventory.inventory.slots[slot as usize].take() else {
                        return; // empty slot
                    };
                    // `count >= stack_count` → drop the whole stack, as today.
                    // Otherwise the slot keeps `stack_count - count` and a new item
                    // entity with `count` items spawns on the player's tile.
                    let (keep_count, drop_count) = if count >= item.stack_count {
                        (0, item.stack_count)
                    } else {
                        (item.stack_count - count, count)
                    };
                    (keep_count, drop_count, item)
                };
                let dropped = Item::new(item.item_type_id, drop_count, item.max_stack);
                let next_id = {
                    let mut next_id = world.get_resource_mut::<NextPersistId>().unwrap();
                    let id = next_id.0;
                    next_id.0 += 1;
                    id
                };
                let _ = world.spawn((player_pos, dropped, crate::game::world::PersistId(next_id)));
                if keep_count > 0 {
                    let mut item = item;
                    item.stack_count = keep_count;
                    let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                    if let Some(inventory) = inventory_mut.as_deref_mut() {
                        inventory.inventory.slots[slot as usize] = Some(item);
                    }
                }
            }
            // Move and Interact are handled by other systems
            PlayerCommand::Move(_)
            | PlayerCommand::Interact
            | PlayerCommand::PlaceSite { .. }
            | PlayerCommand::CancelSite
            | PlayerCommand::Face { .. }
            | PlayerCommand::DebugBoardNextGrid
            | PlayerCommand::Dock
            | PlayerCommand::Undock => {}
        }
    }
}

/// `PlaceSite` system: places a construction site on the faced tile,
/// removing the build cost from the player's inventory.
pub struct PlaceSiteSystem;
impl TickSystem for PlaceSiteSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = match input_buffer.pop_front() {
            Some(PlayerCommand::PlaceSite { action }) => action,
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };
        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Facing>(player_entity).copied() else {
            return;
        };

        let Some((tx, ty)) = player_pos.faced(facing) else {
            return; // out of bounds: ignored, nothing changes
        };
        let gid = player_pos.grid;
        let Some(grid) = grids.get(gid) else {
            return;
        };

        // Action must be valid for this tile.
        if !site_options(&grid.tile_map, tx, ty).contains(&command) {
            return;
        }

        // A site is already there.
        let site_exists = world
            .query::<(&Position, &ConstructionSite)>()
            .iter(world)
            .any(|(pos, _)| pos.is_at(gid, tx, ty));
        if site_exists {
            return;
        }

        // Player, crew or a decoration (reactor) on the tile blocks placement.
        if entity_blocks_placement(world, gid, tx, ty) {
            return;
        }

        match command {
            SiteAction::Build(structure) => {
                let cost = structure_cost(structure);
                // Player must afford the full cost.
                if !inventory_affords(world, player_entity, cost) {
                    return;
                }
                // Remove the cost from the inventory.
                for &(item_type_id, count) in cost {
                    take_from_inventory(world, player_entity, item_type_id, count);
                }
            }
            SiteAction::Deconstruct => {
                // Deconstruct sites cost nothing to place.
            }
        }

        // Spawn the site with progress 0.
        let _ = spawn_with_id(
            world,
            (
                Position::new(gid, tx, ty),
                ConstructionSite {
                    action: command,
                    progress: 0,
                },
            ),
        );

        // Auto-start work: insert WorkingOn on the player, replacing any existing.
        if let Some(mut player_mut) = world.get_mut::<WorkingOn>(player_entity) {
            player_mut.0 = tx;
            player_mut.1 = ty;
        } else {
            world.entity_mut(player_entity).insert(WorkingOn(tx, ty));
        }
    }
}

/// `CancelSite` system: removes the site on the faced tile, refunding the
/// cost for a build site (overflow dropped on the player's tile).
pub struct CancelSiteSystem;
impl TickSystem for CancelSiteSystem {
    fn run(
        &mut self,
        world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        match input_buffer.pop_front() {
            Some(PlayerCommand::CancelSite) => {}
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };
        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Facing>(player_entity).copied() else {
            return;
        };

        let Some((tx, ty)) = player_pos.faced(facing) else {
            return;
        };
        let gid = player_pos.grid;

        // Find the site on the faced tile.
        let mut site_entity = None;
        let mut site_action = None;
        let mut query = world.query::<(Entity, &ConstructionSite)>();
        for (entity, site) in query.iter(world) {
            if let Some(pos) = world.get::<Position>(entity) {
                if pos.is_at(gid, tx, ty) {
                    site_entity = Some(entity);
                    site_action = Some(site.action);
                }
            }
        }

        let Some(site_entity) = site_entity else {
            return;
        };

        // Refund the cost for a build site only.
        if let Some(SiteAction::Build(structure)) = site_action {
            let cost = structure_cost(structure);
            refund_items(world, player_entity, player_pos, cost);
        }

        // Remove the site.
        world.entity_mut(site_entity).despawn();
    }
}

/// `WorkSystem`: each tick the player works on a faced site, raising progress
/// by 1. At 20 the site finishes (unless the result blocks a tile the player
/// or a crew member still stands on). A `Move` (handled by
/// `MovementSystem`) removes `WorkingOn` and keeps progress.
pub struct WorkSystem;
impl TickSystem for WorkSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };
        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Facing>(player_entity).copied() else {
            return;
        };
        let Some(working_on) = world.get::<WorkingOn>(player_entity).copied() else {
            return; // not working on anything
        };
        let (wx, wy) = (working_on.0, working_on.1);

        // The player must still be facing the site to make progress.
        if player_pos.faced(facing) != Some((wx, wy)) {
            return;
        }
        let gid = player_pos.grid;
        let Some(grid) = grids.get_mut(gid) else {
            return;
        };
        let tile_map = &mut grid.tile_map;

        // Find the site entity at (wx, wy).
        let mut site_entity = None;
        let mut site_progress = 0u16;
        let mut site_action = None;
        let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
        for (entity, pos, site) in query.iter(world) {
            if pos.is_at(gid, wx, wy) {
                site_entity = Some(entity);
                site_progress = site.progress;
                site_action = Some(site.action);
            }
        }

        let Some(site_entity) = site_entity else {
            // Site is gone: stop working, keep no progress on a missing site.
            let _ = world.entity_mut(player_entity).remove::<WorkingOn>();
            return;
        };

        let Some(action) = site_action else { return };

        // Progress stops at 20: a finished site that must wait for its tile
        // to clear stays at 20 instead of counting past it.
        let new_progress = site_progress.saturating_add(1).min(SITE_WORK_TICKS);
        if let Some(mut site) = world.get_mut::<ConstructionSite>(site_entity) {
            site.progress = new_progress;
        }

        if new_progress < SITE_WORK_TICKS {
            return;
        }

        // progress == 20: finish unless the result blocks a tile the player
        // or a crew member stands on.
        let would_block = match action {
            SiteAction::Build(structure) => build_blocks(structure),
            SiteAction::Deconstruct => {
                let top = tile_map.tile(wx, wy).unwrap_or(TileKind::Floor);
                let has_subfloor = tile_map.has_subfloor(wx, wy);
                let kind = deconstruct_result_kind(top, has_subfloor, tile_map.underlay());
                matches!(kind, TileKind::Space)
            }
        };

        let occupied = player_pos.is_at(gid, wx, wy)
            || world
                .query::<(Entity, &Position, &crate::game::test_room::Crew)>()
                .iter(world)
                .any(|(_, pos, _)| pos.is_at(gid, wx, wy));

        if would_block && occupied {
            // Wait at 20; finishes on the first tick the tile is clear.
            return;
        }

        finish_site(world, tile_map, player_entity, player_pos, wx, wy, action);
        let _ = world.entity_mut(player_entity).remove::<WorkingOn>();
    }
}

/// Finish a site at progress 20: apply the tile change, move items off a
/// tile that becomes Wall or Space, refund a deconstruct, then remove the site.
fn finish_site(
    world: &mut World,
    tile_map: &mut TileMap,
    player_entity: bevy_ecs::entity::Entity,
    player_pos: Position,
    wx: u16,
    wy: u16,
    action: SiteAction,
) {
    match action {
        SiteAction::Build(structure) => {
            let _ = apply_build(tile_map, wx, wy, structure);
            // Items on a tile that finishes as Wall or Space move to the
            // nearest walkable non-Space tile.
            if matches!(
                tile_map.tile(wx, wy),
                Some(TileKind::Wall | TileKind::Space)
            ) {
                move_items_off_tile(world, player_pos.grid, wx, wy, tile_map);
            }
        }
        SiteAction::Deconstruct => {
            let result = deconstruct(tile_map, wx, wy);
            // Items on a tile that becomes Wall or Space move to the nearest
            // walkable non-Space tile.
            if matches!(result.kind, TileKind::Wall | TileKind::Space) {
                move_items_off_tile(world, player_pos.grid, wx, wy, tile_map);
            }
            // Refund the cost: inventory first, overflow dropped on the
            // player's tile.
            refund_items(world, player_entity, player_pos, result.refund);
        }
    }

    // Remove the site entity.
    let mut site_entity = None;
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, pos, _site) in query.iter(world) {
        if pos.is_at(player_pos.grid, wx, wy) {
            site_entity = Some(entity);
        }
    }
    if let Some(entity) = site_entity {
        world.entity_mut(entity).despawn();
    }
}

/// True when a player, crew member, or decoration (reactor) stands on tile
/// `(x, y)` of grid `grid`.
fn entity_blocks_placement(world: &mut World, grid: GridId, x: u16, y: u16) -> bool {
    let mut query = world.query::<(Entity, &Position)>();
    for (entity, pos) in query.iter(world) {
        if pos.is_at(grid, x, y)
            && (world
                .get::<crate::game::test_room::Player>(entity)
                .is_some()
                || world.get::<crate::game::test_room::Crew>(entity).is_some()
                || world
                    .get::<crate::game::world::Decoration>(entity)
                    .is_some_and(|d| d.kind == 1))
        {
            return true;
        }
    }
    false
}

/// True when the player's inventory holds at least `cost`.
fn inventory_affords(
    world: &World,
    player_entity: bevy_ecs::entity::Entity,
    cost: &'static [(u16, u16)],
) -> bool {
    let Some(container) = world.get::<ItemContainer>(player_entity) else {
        return false;
    };
    let inventory = &container.inventory;
    for &(item_type_id, count) in cost {
        let owned = inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == item_type_id)
            .map(|i| i.stack_count)
            .sum::<u16>();
        if owned < count {
            return false;
        }
    }
    true
}

/// Remove exactly `count` of `item_type_id` from the player's inventory.
/// Assumes the inventory affords it.
fn take_from_inventory(
    world: &mut World,
    player_entity: bevy_ecs::entity::Entity,
    item_type_id: u16,
    count: u16,
) {
    let mut remaining = count;
    {
        let mut container = world.get_mut::<ItemContainer>(player_entity).unwrap();
        let inventory = &mut container.inventory;
        for slot in inventory.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if let Some(item) = slot {
                if item.item_type_id == item_type_id {
                    let take = remaining.min(item.stack_count);
                    item.stack_count -= take;
                    remaining -= take;
                    if item.stack_count == 0 {
                        *slot = None;
                    }
                }
            }
        }
    }
    debug_assert_eq!(remaining, 0, "inventory was checked to afford the cost");
}

/// Add `cost` items to the player's inventory; drop any overflow as ground
/// items on the player's tile.
fn refund_items(
    world: &mut World,
    player_entity: bevy_ecs::entity::Entity,
    player_pos: Position,
    cost: &'static [(u16, u16)],
) {
    for &(item_type_id, count) in cost {
        if count == 0 {
            continue;
        }
        let max_stack = crate::game::items::item_kind(item_type_id)
            .map(|k| k.max_stack)
            .unwrap_or(1);
        let item = Item::new(item_type_id, count, max_stack);
        let leftover = {
            let mut container = world.get_mut::<ItemContainer>(player_entity).unwrap();
            container.inventory.add_item(item)
        };
        if let Some(leftover) = leftover {
            // Drop what doesn't fit as ground items on the player's tile.
            drop_ground_items(world, player_pos, leftover);
        }
    }
}

/// Spawn `item` as a ground item entity at `at`.
fn drop_ground_items(world: &mut World, at: Position, item: Item) {
    let _ = spawn_with_id(world, (at, item));
}

/// Move every ground item on tile `(sx, sy)` of grid `grid` (whose map is
/// `tile_map`) to the nearest walkable non-Space tile, searching outward ring
/// by ring with tie order (y, x).
fn move_items_off_tile(world: &mut World, grid: GridId, sx: u16, sy: u16, tile_map: &TileMap) {
    let target = nearest_walkable(tile_map, sx, sy);
    let Some((tx, ty)) = target else {
        return;
    };
    let mut to_move: Vec<bevy_ecs::entity::Entity> = Vec::new();
    let mut query = world.query::<(Entity, &Position, &Item)>();
    for (entity, pos, _item) in query.iter(world) {
        if pos.is_at(grid, sx, sy) {
            to_move.push(entity);
        }
    }
    for entity in to_move {
        if let Some(mut pos) = world.get_mut::<Position>(entity) {
            pos.x = tx;
            pos.y = ty;
        }
    }
}

/// Debug boarding: moves the player onto the next grid when a
/// `DebugBoardNextGrid` command is at the front of the queue.
pub struct BoardSystem;

impl TickSystem for BoardSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        if input_buffer.front() != Some(&PlayerCommand::DebugBoardNextGrid) {
            return;
        }
        input_buffer.pop_front();
        let Some(player) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
            return;
        };
        let Some(here) = world.get::<Position>(player).copied() else {
            return;
        };
        let target = grids
            .iter()
            .map(|g| g.id)
            .find(|id| *id > here.grid)
            .unwrap_or_else(|| grids.primary().id);
        if target == here.grid {
            return;
        }
        let Some(arrival) = grids.get(target).and_then(|g| arrival_tile(&g.tile_map)) else {
            return;
        };
        let mut entity = world.entity_mut(player);
        entity.insert(Position::new(target, arrival.0, arrival.1));
        let _ = entity.remove::<WorkingOn>();
        let _ = entity.remove::<Path>();
    }
}

/// What the last Dock or Undock command did, for the player to read: a
/// presentation resource, not saved or hashed. Taken by
/// [`GameEngine::take_dock_notice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::system::Resource)]
pub struct DockNotice(pub &'static str);

/// Dock system: runs `PlayerCommand::Dock` and `PlayerCommand::Undock` for
/// the grid the player is on, then rebuilds every docked grid's transform
/// from its tree's root (every tick, never accumulated).
///
/// Undocking is refused while anything stands in either port tile. It drops
/// every crew path that crosses a dock, so nobody tries to walk across a
/// link that no longer exists.
pub struct DockSystem;

impl TickSystem for DockSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = input_buffer.front().copied();
        if matches!(command, Some(PlayerCommand::Dock | PlayerCommand::Undock)) {
            input_buffer.pop_front();
            let ship = world
                .get_resource::<DesignatedPlayer>()
                .and_then(|d| d.0)
                .and_then(|p| world.get::<Position>(p))
                .map(|p| p.grid);
            if let Some(ship) = ship {
                let notice = if command == Some(PlayerCommand::Dock) {
                    match crate::game::dock::dock(grids, ship) {
                        Ok(_) => "Docked",
                        Err(why) => why,
                    }
                } else {
                    let occupied: std::collections::HashSet<Position> =
                        world.query::<&Position>().iter(world).copied().collect();
                    match crate::game::dock::undock(grids, ship, |p| occupied.contains(&p)) {
                        Ok(_) => {
                            drop_paths_across_docks(world);
                            "Undocked"
                        }
                        Err(why) => why,
                    }
                };
                world.insert_resource(DockNotice(notice));
            }
        }
        crate::game::dock::update_transforms(grids);
    }
}

/// Clear every path that steps from one grid to another.
fn drop_paths_across_docks(world: &mut World) {
    let mut query = world.query::<(&Position, &mut Path)>();
    for (pos, mut path) in query.iter_mut(world) {
        let mut grid = pos.grid;
        let crosses = path.0.iter().any(|s| {
            let changed = s.grid != grid;
            grid = s.grid;
            changed
        });
        if crosses {
            path.0.clear();
        }
    }
}

/// Where someone boarding a grid arrives: its centre tile if walkable,
/// otherwise the nearest walkable tile to it.
fn arrival_tile(tile_map: &TileMap) -> Option<(u16, u16)> {
    let (cx, cy) = (tile_map.width() / 2, tile_map.height() / 2);
    if !tile_map.is_blocked(cx, cy) {
        return Some((cx, cy));
    }
    nearest_walkable(tile_map, cx, cy)
}

/// Nearest walkable (not blocked) tile to `(sx, sy)`, searching outward ring
/// by ring with a fixed tie order of (y, x).
fn nearest_walkable(tile_map: &TileMap, sx: u16, sy: u16) -> Option<(u16, u16)> {
    let width = tile_map.width();
    let height = tile_map.height();
    let max_radius = width.max(height) as u32;
    for radius in 1u32..=max_radius {
        let y_start = sy.saturating_sub(radius as u16);
        let y_end = (sy as u32 + radius).min(height as u32 - 1) as u16;
        for y in y_start..=y_end {
            let x_start = sx.saturating_sub(radius as u16);
            let x_end = (sx as u32 + radius).min(width as u32 - 1) as u16;
            for x in x_start..=x_end {
                // Only cells on the boundary of this radius square.
                if (x as i32 - sx as i32).abs() != radius as i32
                    && (y as i32 - sy as i32).abs() != radius as i32
                {
                    continue;
                }
                if !tile_map.is_blocked(x, y) {
                    return Some((x, y));
                }
            }
        }
    }
    None
}

/// The tile kind a deconstruct produces, given the current top kind,
/// subfloor flag and map underlay.
fn deconstruct_result_kind(top: TileKind, has_subfloor: bool, underlay: Underlay) -> TileKind {
    match top {
        TileKind::Wall
        | TileKind::Door
        | TileKind::Airlock
        | TileKind::Machine
        | TileKind::Storage
        | TileKind::Cable
        | TileKind::Lamp => TileKind::Floor,
        TileKind::Floor => {
            if has_subfloor {
                TileKind::Subfloor
            } else {
                underlay_tile(underlay)
            }
        }
        TileKind::Subfloor => underlay_tile(underlay),
        TileKind::Ground | TileKind::Space => top,
    }
}

fn underlay_tile(underlay: Underlay) -> TileKind {
    match underlay {
        Underlay::Ground => TileKind::Ground,
        Underlay::Space => TileKind::Space,
    }
}

/// The fixed-order system schedule every engine runs.
fn default_schedule() -> SystemSchedule {
    let mut schedule = SystemSchedule::new();
    // Register Phase 1 systems in order: Face -> PlaceSite -> CancelSite ->
    // Movement -> Interact -> Work -> Power -> Atmosphere -> Item -> CrewPlan ->
    // CrewMove -> Physics -> Entity -> World
    schedule.register("face", Box::new(FaceSystem), SystemConfig::default());
    schedule.register(
        "place_site",
        Box::new(PlaceSiteSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "cancel_site",
        Box::new(CancelSiteSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "movement",
        Box::new(MovementSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "interact",
        Box::new(InteractSystem),
        SystemConfig::default(),
    );
    // Debug boarding (F7) runs right after movement, before work.
    schedule.register("board", Box::new(BoardSystem), SystemConfig::default());
    // Dock and Undock, then every docked grid's transform from its root.
    schedule.register("dock", Box::new(DockSystem), SystemConfig::default());
    schedule.register("work", Box::new(WorkSystem), SystemConfig::default());
    schedule.register(
        "power",
        Box::new(PowerSystem::new()),
        SystemConfig::default(),
    );
    // Atmosphere runs after power, on a configurable interval (default every tick).
    schedule.register(
        "atmosphere",
        Box::new(AtmosphereSystem),
        SystemConfig {
            run_condition: RunCondition::FixedInterval(ATMOS_TICK_INTERVAL),
            ..Default::default()
        },
    );
    // Lighting runs after power and atmosphere. It caches the derived
    // light map and recomputes only when its inputs change.
    schedule.register(
        "light",
        Box::new(LightSystem::new()),
        SystemConfig::default(),
    );
    schedule.register("item", Box::new(ItemSystem), SystemConfig::default());
    schedule.register(
        "crew_plan",
        Box::new(CrewPlanSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "crew_move",
        Box::new(CrewMoveSystem),
        SystemConfig::default(),
    );
    schedule.register("physics", Box::new(PhysicsSystem), SystemConfig::default());
    schedule.register("entity", Box::new(EntitySystem), SystemConfig::default());
    schedule.register("world", Box::new(WorldSystem), SystemConfig::default());
    schedule
}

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
    let (x, y, angle) = record.transform;
    let mut grid = Grid::new(
        GridId(record.id),
        tile_map,
        GridTransform { x, y, angle },
        record.anchored,
    );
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

/// Every persisted decoration (reactors and the like) with its position.
fn decorations(world: &mut World) -> Vec<(Position, u16)> {
    world
        .query::<(&Position, &Decoration)>()
        .iter(world)
        .map(|(p, d)| (*p, d.kind))
        .collect()
}

/// Wraps a `bevy_ecs` world plus the grids (stations and ships) and the
/// command input buffer. Single-threaded; all state changes happen inside
/// `tick`.
pub struct GameEngine {
    /// Every grid: tiles, atmosphere, light and power. Today only the primary
    /// grid exists.
    pub grids: Grids,
    /// `bevy_ecs` world holding entities/components (`Position`, ...).
    pub ecs: World,
    /// Buffered commands, resolved FIFO: exactly one consumed per tick.
    input_buffer: VecDeque<PlayerCommand>,
    /// Player entity whose `Position` movement intents mutate.
    player: Option<Entity>,
    tick_count: u64,
    /// Fixed-order system schedule.
    schedule: SystemSchedule,
    /// Debug flag for optional logging.
    debug: bool,
}

/// Maximum number of commands that may be queued in `input_buffer`.
/// Prevents unbounded memory growth from a fast input source
/// outpacing the fixed tick rate.
const MAX_QUEUED_INTENTS: usize = 1000;

impl GameEngine {
    pub fn new(tile_map: TileMap) -> Self {
        let schedule = default_schedule();

        let mut ecs = World::new();
        // Insert the DesignatedPlayer resource (initially None)
        ecs.insert_resource(DesignatedPlayer(None));
        // Insert the NextPersistId resource starting at 1
        ecs.insert_resource(NextPersistId(1));
        // Insert the simulation RNG with a fixed seed so runs are deterministic
        ecs.insert_resource(SimRng::new(0x5EED_5EED_5EED_5EED));
        // The map becomes the primary grid, an anchored station. Its power
        // and light are derived, and computed straight away so they are
        // correct before the first tick.
        let mut grids = Grids::new();
        grids.spawn_grid(tile_map, GridTransform::IDENTITY, true);

        let mut engine = Self {
            grids,
            ecs,
            input_buffer: VecDeque::new(),
            player: None,
            tick_count: 0,
            schedule,
            debug: false,
        };
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// Set debug mode for optional logging.
    pub fn set_debug(&mut self, debug: bool) {
        self.debug = debug;
    }

    /// Construct a test engine with a 10x10 enclosed room and a player at the center.
    pub fn new_with_test_room() -> Self {
        let mut tile_map = TileMap::filled(
            TileMap::TEST_ROOM_WIDTH,
            TileMap::TEST_ROOM_HEIGHT,
            TileKind::Floor,
        );
        // Add border walls: x=0, x=width-1, y=0, y=height-1
        for x in 0..TileMap::TEST_ROOM_WIDTH {
            tile_map
                .set_tile(x, 0, TileKind::Wall)
                .expect("wall tile in bounds");
            tile_map
                .set_tile(x, TileMap::TEST_ROOM_HEIGHT - 1, TileKind::Wall)
                .expect("wall tile in bounds");
        }
        for y in 0..TileMap::TEST_ROOM_HEIGHT {
            tile_map
                .set_tile(0, y, TileKind::Wall)
                .expect("wall tile in bounds");
            tile_map
                .set_tile(TileMap::TEST_ROOM_WIDTH - 1, y, TileKind::Wall)
                .expect("wall tile in bounds");
        }
        let mut engine = GameEngine::new(tile_map);
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);
        engine
    }

    /// Construct a demo engine with a 180x180 demo map containing a space station
    /// layout that uses all 7 `TileKind`s, plus entities at specified positions.
    ///
    /// Unlike `new_with_test_room`, this spawns several entities at interesting
    /// positions so the 2D renderer's sprite drawing, camera pan/zoom, and
    /// view-rect culling can all be observed.
    pub fn new_demo_scene() -> Self {
        let mut tile_map = TileMap::filled(
            TileMap::DEMO_ROOM_WIDTH,
            TileMap::DEMO_ROOM_HEIGHT,
            TileKind::Floor,
        );
        // Outer border walls at x=0, x=179, y=0, y=179
        for x in 0..TileMap::DEMO_ROOM_WIDTH {
            let _ = tile_map.set_tile(x, 0, TileKind::Wall);
            let _ = tile_map.set_tile(x, TileMap::DEMO_ROOM_HEIGHT - 1, TileKind::Wall);
        }
        for y in 0..TileMap::DEMO_ROOM_HEIGHT {
            let _ = tile_map.set_tile(0, y, TileKind::Wall);
            let _ = tile_map.set_tile(TileMap::DEMO_ROOM_WIDTH - 1, y, TileKind::Wall);
        }
        // Build the demo station layout (hull, rooms, corridor, etc.)
        crate::game::demo_scene::build_demo_station(&mut tile_map);
        let mut engine = GameEngine::new(tile_map);
        // Replace default atmosphere with demo atmosphere (station starts full of air)
        let station = engine.grids.primary_mut();
        station.atmos = Atmosphere::new_demo(&station.tile_map);
        let demo = setup_demo_scene(&mut engine.ecs);
        engine.set_player(demo.player);
        // The demo shuttle: a second grid, docked to the station's airlock.
        let shuttle = engine.grids.spawn_grid(
            crate::game::demo_scene::build_demo_shuttle(),
            crate::game::demo_scene::SHUTTLE_TRANSFORM,
            false,
        );
        let ship = engine.grids.get_mut(shuttle).expect("shuttle just spawned");
        ship.atmos = Atmosphere::new_filled(&ship.tile_map);
        let (rx, ry) = crate::game::demo_scene::SHUTTLE_REACTOR;
        let _ = engine.spawn_with_id((Position::new(shuttle, rx, ry), Decoration { kind: 1 }));
        crate::game::dock::dock(&mut engine.grids, shuttle)
            .expect("the demo shuttle starts docked");
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// The primary grid's tile map.
    pub fn tile_map(&self) -> &TileMap {
        &self.grids.primary().tile_map
    }

    /// The primary grid's tile map, mutably (scene setup and tests).
    pub fn tile_map_mut(&mut self) -> &mut TileMap {
        &mut self.grids.primary_mut().tile_map
    }

    /// Spawn an entity with a PersistId assigned from the NextPersistId counter.
    ///
    /// This is the preferred way to spawn entities that need persistent identity
    /// across save/load cycles. The entity will be assigned the next available
    /// PersistId, and the counter will be incremented.
    pub fn spawn_with_id(&mut self, bundle: impl bevy_ecs::bundle::Bundle) -> Entity {
        let next_id = {
            let mut next_id = self.ecs.get_resource_mut::<NextPersistId>().unwrap();
            let id = next_id.0;
            next_id.0 += 1;
            id
        };
        let entity = self
            .ecs
            .spawn((bundle, crate::game::world::PersistId(next_id)))
            .id();
        entity
    }

    /// Designate the entity that movement intents move.
    /// Also assigns a PersistId and Facing if the entity doesn't already have them.
    pub fn set_player(&mut self, entity: Entity) {
        self.player = Some(entity);
        self.ecs.insert_resource(DesignatedPlayer(Some(entity)));
        // Ensure the player has a PersistId
        if self
            .ecs
            .get::<crate::game::world::PersistId>(entity)
            .is_none()
        {
            let next_id = {
                let mut next_id = self.ecs.get_resource_mut::<NextPersistId>().unwrap();
                let id = next_id.0;
                next_id.0 += 1;
                id
            };
            self.ecs
                .entity_mut(entity)
                .insert(crate::game::world::PersistId(next_id));
        }
        // Ensure the player has a Facing (default down)
        if self.ecs.get::<Facing>(entity).is_none() {
            self.ecs.entity_mut(entity).insert(Facing::down());
        }
    }

    pub fn player(&self) -> Option<Entity> {
        self.player
    }

    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// The grid the player is on, or the primary grid when there is no
    /// player. Renderers draw this grid.
    pub fn view_grid(&self) -> &Grid {
        self.player_position()
            .and_then(|p| self.grids.get(p.grid))
            .unwrap_or_else(|| self.grids.primary())
    }

    /// The primary grid's power status from the most recent tick.
    pub fn power_status(&self) -> &PowerStatus {
        &self.grids.primary().power
    }

    /// The primary grid's light map from the most recent tick.
    pub fn light_map(&self) -> &LightMap {
        &self.grids.primary().light
    }

    /// The primary grid's atmosphere, for read-only use by renderers.
    pub fn atmosphere(&self) -> &Atmosphere {
        &self.grids.primary().atmos
    }

    /// Rebuild every grid's `PowerStatus` from its tiles and decorations.
    fn rebuild_power_status(&mut self) {
        // The same rules as every tick, docks included.
        PowerSystem::new().run(&mut self.ecs, &mut self.grids, 0, &mut VecDeque::new());
    }

    /// Recompute every grid's derived `LightMap` from its tiles, power,
    /// reactors and (on the player's grid) the player's position.
    fn rebuild_light_map(&mut self) {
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

    /// Player position snapshot for read-only consumption by renderers.
    pub fn player_position(&self) -> Option<Position> {
        self.player
            .and_then(|e| self.ecs.get::<Position>(e))
            .copied()
    }

    /// Player facing direction for read-only consumption by renderers.
    /// What the last Dock or Undock command did, if not read yet.
    pub fn take_dock_notice(&mut self) -> Option<&'static str> {
        self.ecs.remove_resource::<DockNotice>().map(|n| n.0)
    }

    pub fn player_facing(&self) -> Option<Facing> {
        self.player.and_then(|e| self.ecs.get::<Facing>(e)).copied()
    }

    /// The player's timed action in progress, or `None` when the player is
    /// not busy.
    ///
    /// Today the only timed action is work on a construction site: the
    /// player has `WorkingOn` for a tile they face that holds a site. The
    /// progress is the site's, out of [`SITE_WORK_TICKS`]. A site waiting at
    /// full progress for its tile to clear still reports, at 100%.
    pub fn player_action(&mut self) -> Option<crate::game::PlayerAction> {
        use crate::game::{PlayerAction, PlayerActionKind};
        let player = self.player()?;
        let work = *self.ecs.get::<WorkingOn>(player)?;
        let pos = *self.ecs.get::<Position>(player)?;
        let facing = *self.ecs.get::<Facing>(player)?;
        if pos.faced(facing) != Some((work.0, work.1)) {
            return None;
        }
        let (action, progress) = self
            .construction_sites()
            .into_iter()
            .find(|(x, y, _, _)| (*x, *y) == (work.0, work.1))
            .map(|(_, _, action, progress)| (action, progress))?;
        let kind = match action {
            SiteAction::Build(structure) => PlayerActionKind::Build(structure),
            SiteAction::Deconstruct => PlayerActionKind::Deconstruct(
                self.grids.get(pos.grid)?.tile_map.tile(work.0, work.1)?,
            ),
        };
        Some(PlayerAction {
            kind,
            progress,
            total: SITE_WORK_TICKS,
        })
    }

    /// Construction sites on the view grid ([`Self::view_grid`]):
    /// `(tile_x, tile_y, action, progress)`. Read-only consumption by
    /// renderers.
    pub fn construction_sites(&mut self) -> Vec<(u16, u16, SiteAction, u16)> {
        let grid = self.view_grid().id;
        self.construction_sites_on(grid)
    }

    /// Construction sites on `grid`: `(tile_x, tile_y, action, progress)`.
    pub fn construction_sites_on(&mut self, grid: GridId) -> Vec<(u16, u16, SiteAction, u16)> {
        let mut sites: Vec<(u16, u16, SiteAction, u16)> = Vec::new();
        let mut query = self.ecs.query::<(&Position, &ConstructionSite)>();
        for (pos, site) in query.iter(&self.ecs) {
            if pos.grid == grid {
                sites.push((pos.x, pos.y, site.action, site.progress));
            }
        }
        sites.sort_by_key(|(x, y, _, _)| (*y, *x));
        sites
    }

    /// Entities on the view grid ([`Self::view_grid`]), exposed as
    /// read-only render data.
    ///
    /// This is the only sanctioned way for render code to inspect engine
    /// entity state; `engine.ecs` is not accessible from render modules.
    pub fn render_entities(&mut self) -> Vec<crate::render::RenderEntity> {
        let grid = self.view_grid().id;
        self.render_entities_on(grid)
    }

    /// Entities on `grid`, as read-only render data in that grid's tile
    /// coordinates.
    pub fn render_entities_on(&mut self, grid: GridId) -> Vec<crate::render::RenderEntity> {
        let mut entities: Vec<crate::render::RenderEntity> = Vec::new();

        // Player (layer 2 - on top)
        let mut query = self.ecs.query::<(
            Entity,
            &Position,
            &super::test_room::Player,
            Option<&Facing>,
        )>();
        for (_, pos, _player, facing) in query.iter(&self.ecs) {
            if pos.grid != grid {
                continue;
            }
            let flip_x = facing.map(|f| f.0 < 0).unwrap_or(false);
            entities.push(crate::render::RenderEntity {
                sprite: PLAYER_SPRITE,
                position: (u32::from(pos.x), u32::from(pos.y)),
                layer: 2,
                tint: (0, 0, 0, 0),
                flip_x,
            });
        }

        // Crew (layer 1)
        let mut query = self.ecs.query::<(
            Entity,
            &Position,
            &super::test_room::Crew,
            Option<&Facing>,
            Option<&super::world::CrewRole>,
        )>();
        for (_, pos, _crew, facing, role) in query.iter(&self.ecs) {
            if pos.grid != grid {
                continue;
            }
            let flip_x = facing.map(|f| f.0 < 0).unwrap_or(false);
            let sprite = role
                .map(|r| match r.0 {
                    crate::game::routine::CrewRole::Engineer => ENGINEER_SPRITE,
                    crate::game::routine::CrewRole::Quartermaster => QUARTERMASTER_SPRITE,
                })
                .unwrap_or(CREW_SPRITE);
            entities.push(crate::render::RenderEntity {
                sprite,
                position: (u32::from(pos.x), u32::from(pos.y)),
                layer: 1,
                tint: (0, 0, 0, 0),
                flip_x,
            });
        }

        // Reactor/Decorations (layer 1)
        let mut query = self
            .ecs
            .query::<(Entity, &Position, &super::world::Decoration)>();
        for (_, pos, decoration) in query.iter(&self.ecs) {
            if pos.grid != grid {
                continue;
            }
            // Kind 1 = reactor
            if decoration.kind == 1 {
                entities.push(crate::render::RenderEntity {
                    sprite: REACTOR_SPRITE,
                    position: (u32::from(pos.x), u32::from(pos.y)),
                    layer: 1,
                    tint: (0, 0, 0, 0),
                    flip_x: false,
                });
            }
        }

        // Items (layer 0 - bottom)
        let mut query = self.ecs.query::<(Entity, &Position, &Item)>();
        for (_, pos, item) in query.iter(&self.ecs) {
            if pos.grid != grid {
                continue;
            }
            entities.push(crate::render::RenderEntity {
                sprite: item_sprite(item.item_type_id),
                position: (u32::from(pos.x), u32::from(pos.y)),
                layer: 0,
                tint: (0, 0, 0, 0),
                flip_x: false,
            });
        }

        // Sort by layer ascending (stable sort to keep insertion order within layer)
        entities.sort_by_key(|e| e.layer);

        entities
    }

    /// Items on the player's tile, sorted by ascending `PersistId`, with how
    /// many of each fit in the player's inventory. Read-only render data.
    pub fn ground_items(&mut self) -> Vec<crate::render::snapshot::GroundItemRow> {
        let Some(player) = self.player else {
            return Vec::new();
        };
        let Some(player_pos) = self.ecs.get::<Position>(player).copied() else {
            return Vec::new();
        };
        let mut rows: Vec<crate::render::snapshot::GroundItemRow> = Vec::new();
        let mut query = self
            .ecs
            .query::<(&crate::game::world::PersistId, &Position, &Item)>();
        for (persist_id, pos, item) in query.iter(&self.ecs) {
            if *pos == player_pos {
                let space = self
                    .ecs
                    .get::<ItemContainer>(player)
                    .map(|c| c.inventory.space_for(item.item_type_id, item.max_stack))
                    .unwrap_or(0);
                let name = crate::game::items::item_kind(item.item_type_id)
                    .map(|k| k.name.to_string())
                    .unwrap_or_else(|| "Unknown".to_string());
                rows.push(crate::render::snapshot::GroundItemRow {
                    id: persist_id.0,
                    name,
                    count: item.stack_count,
                    fits: item.stack_count.min(space),
                });
            }
        }
        rows.sort_by_key(|row| row.id);
        rows
    }

    /// Crew debug data for the F3 overlay and F4 path view.
    /// Returns the crew on the view grid, sorted by PersistId.
    pub fn crew_debug(&mut self) -> Vec<crate::render::snapshot::CrewDebug> {
        let grid = self.view_grid().id;
        let mut crew: Vec<(u64, crate::render::snapshot::CrewDebug)> = Vec::new();
        let mut query = self.ecs.query::<(
            Entity,
            &crate::game::world::PersistId,
            &Position,
            &crate::game::test_room::Crew,
            Option<&crate::game::world::CrewRole>,
            Option<&crate::game::world::Routine>,
            Option<&Path>,
        )>();
        for (_entity, persist_id, pos, _crew, role, routine, path) in query.iter(&self.ecs) {
            if pos.grid != grid {
                continue;
            }
            let role_name = role
                .map(|r| match r.0 {
                    crate::game::routine::CrewRole::Engineer => "engineer",
                    crate::game::routine::CrewRole::Quartermaster => "quartermaster",
                })
                .unwrap_or("crew");
            let phase_name = routine
                .map(|r| match r.phase {
                    crate::game::routine::Phase::Home => "home",
                    crate::game::routine::Phase::Work => "work",
                })
                .unwrap_or("idle");
            crew.push((
                persist_id.0,
                crate::render::snapshot::CrewDebug {
                    id: persist_id.0,
                    role: role_name,
                    phase: phase_name,
                    position: (u32::from(pos.x), u32::from(pos.y)),
                    path: path
                        .map(|p| {
                            p.0.iter()
                                .filter(|s| s.grid == pos.grid)
                                .map(|s| (u32::from(s.x), u32::from(s.y)))
                                .collect()
                        })
                        .unwrap_or_default(),
                },
            ));
        }
        crew.sort_by_key(|(id, _)| *id);
        crew.into_iter().map(|(_, d)| d).collect()
    }

    /// Queue a move command. Nothing is applied until the next `tick`, which takes
    /// exactly one queued command. Unconsumed commands remain queued across
    /// ticks (never lost). If the buffer is full, the oldest command is
    /// dropped to prevent unbounded memory growth.
    pub fn enqueue_move(&mut self, intent: MoveIntent) {
        self.enqueue(PlayerCommand::Move(intent));
    }

    /// Queue any player command.
    pub fn enqueue(&mut self, command: PlayerCommand) {
        if self.input_buffer.len() >= MAX_QUEUED_INTENTS {
            self.input_buffer.pop_front();
        }
        self.input_buffer.push_back(command);
    }

    /// Number of commands currently queued.
    pub fn queued_intents(&self) -> usize {
        self.input_buffer.len()
    }

    /// Advance the simulation one discrete step. Always increments
    /// `tick_count`, even with an empty buffer. At most one command is consumed
    /// per tick; a blocked move or failed interact drops the command and leaves
    /// state unchanged (except for Facing updates on moves).
    pub fn tick(&mut self) {
        // Run all systems in order via schedule
        self.schedule.run_all(
            &mut self.ecs,
            &mut self.grids,
            self.tick_count,
            &mut self.input_buffer,
        );

        self.tick_count += 1;

        if self.debug {
            if let Some(pos) = self.player_position() {
                println!(
                    "[debug] tick={} player=({}, {})",
                    self.tick_count, pos.x, pos.y
                );
            }
        }
    }

    /// Register a new system dynamically (for Phase 2+).
    pub fn register_system(
        &mut self,
        name: impl Into<String>,
        system: Box<dyn TickSystem>,
        config: SystemConfig,
    ) -> usize {
        self.schedule.register(name, system, config)
    }

    /// Returns the canonical simulation state for hashing and saving.
    ///
    /// This includes all entities with PersistId, sorted by id ascending.
    pub fn sim_state(&mut self) -> crate::game::state::SimState {
        use crate::game::state::{EntityRecord, ItemRecord, SimState};
        use crate::game::world::{
            Facing, Item, ItemContainer, MoveSpeed, OpenedDoor, Path, PersistId, Position,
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
            Option<&Facing>,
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
                    let facing_record = facing.map(|f| (f.0, f.1));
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
            CrewRole, Facing, Item, ItemContainer, MoveIntent, PersistId, PlayerCommand, Position,
            Routine,
        };

        let mut grids = Grids::new();
        for record in &state.grids {
            grids.insert(grid_from_record(record));
        }
        grids.docks.set_links(state.docks.clone());

        let schedule = default_schedule();

        let mut ecs = World::new();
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

            // Add Facing
            if let Some((dx, dy)) = entity_record.facing {
                ecs.entity_mut(entity).insert(Facing(dx, dy));
            }

            // Add Decoration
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
    use crate::game::pathfinding::{crew_can_enter, find_path};
    use crate::game::test_room::{setup_test_room, Crew};
    use crate::game::world::{
        Facing, MoveIntent, MoveSpeed, OpenedDoor, Path, PersistId, PlayerCommand, Position,
        Routine, StepCooldown, TileKind, TileMap, TileState,
    };
    use crate::launcher::save_system::{load_game, save_game};
    use crate::render::{build_snapshot, ui, StarstrataInput};
    use tempfile::tempdir;

    fn engine_with_test_room() -> GameEngine {
        GameEngine::new_with_test_room()
    }

    fn player_pos(engine: &GameEngine) -> Position {
        engine.player_position().expect("player position")
    }

    /// PersistId of the highest-id item of `item_type_id` on the player's tile,
    /// if any.
    fn ground_item_id_at_player(engine: &mut GameEngine, item_type_id: u16) -> Option<u64> {
        let player = engine.player()?;
        let pos = engine.ecs.get::<Position>(player).copied()?;
        engine
            .ecs
            .query::<(&Position, &Item, &PersistId)>()
            .iter(&engine.ecs)
            .filter(|(p, item, _)| **p == pos && item.item_type_id == item_type_id)
            .map(|(_, _, pid)| pid.0)
            .max()
    }

    #[test]
    fn player_moves_right_when_floor_ahead() {
        let mut engine = engine_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(6, 5)));
        assert_eq!(engine.tick_count(), 1);
    }

    #[test]
    fn move_into_wall_is_dropped() {
        let mut engine = engine_with_test_room();
        for _ in 0..4 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
        assert_eq!(engine.tick_count(), 5);
    }

    #[test]
    fn out_of_bounds_intent_is_dropped() {
        let mut engine = engine_with_test_room();
        for _ in 0..6 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
        assert_eq!(engine.tick_count(), 6);
    }

    #[test]
    fn tick_count_increments_and_queue_persists() {
        let mut engine = engine_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.enqueue_move(MoveIntent::right());
        assert_eq!(engine.queued_intents(), 2);

        engine.tick();
        assert_eq!(engine.tick_count(), 1);
        assert_eq!(player_pos(&engine), Position::primary(6, 5));
        assert_eq!(engine.queued_intents(), 1, "second intent stays queued");

        engine.tick();
        assert_eq!(engine.tick_count(), 2);
        assert_eq!(player_pos(&engine), Position::primary(7, 5));
        assert_eq!(engine.queued_intents(), 0);

        engine.tick();
        assert_eq!(engine.tick_count(), 3);
        assert_eq!(player_pos(&engine), Position::primary(7, 5));
    }

    #[test]
    fn tick_count_increments() {
        let mut engine = engine_with_test_room();
        for expected in 1..=3 {
            engine.tick();
            assert_eq!(engine.tick_count(), expected);
        }
    }

    #[test]
    fn deterministic_100_tick_sequence() {
        let mut a = engine_with_test_room();
        let mut b = engine_with_test_room();
        let sequence = (0..100)
            .map(|i| match i % 4 {
                0 => MoveIntent::right(),
                1 => MoveIntent::right(),
                2 => MoveIntent::up(),
                _ => MoveIntent::down(),
            })
            .collect::<Vec<_>>();
        for intent in &sequence {
            a.enqueue_move(*intent);
            b.enqueue_move(*intent);
        }
        for _ in 0..100 {
            a.tick();
            b.tick();
        }
        assert_eq!(player_pos(&a), player_pos(&b));
        assert_eq!(a.tick_count(), b.tick_count());
        assert_eq!(a.tick_count(), 100);
        assert_eq!(player_pos(&a), Position::primary(8, 5));
    }

    #[test]
    fn headless_dry_run_20_ticks() {
        let mut engine = GameEngine::new_with_test_room();

        let sequence = vec![
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::up(),
            MoveIntent::up(),
            MoveIntent::up(),
            MoveIntent::left(),
            MoveIntent::left(),
            MoveIntent::down(),
        ];
        for intent in sequence {
            engine.enqueue_move(intent);
        }

        for _ in 0..20 {
            engine.tick();
        }

        assert_eq!(engine.tick_count(), 20);
        assert_eq!(engine.player_position(), Some(Position::primary(6, 3)));
    }

    #[test]
    fn dynamic_system_registration() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));

        struct CustomSystem;
        impl TickSystem for CustomSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _grids: &mut Grids,
                _tick: u64,
                _input_buffer: &mut VecDeque<PlayerCommand>,
            ) {
            }
        }
        let idx = engine.register_system(
            "custom_test",
            Box::new(CustomSystem),
            SystemConfig::default(),
        );

        assert!(idx >= 4);

        engine.tick();
        assert_eq!(engine.tick_count(), 1);
    }

    #[test]
    fn fixed_interval_run_condition() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);

        struct CounterSystem;
        impl TickSystem for CounterSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _grids: &mut Grids,
                _tick: u64,
                _input_buffer: &mut VecDeque<PlayerCommand>,
            ) {
            }
        }
        engine.register_system(
            "counter",
            Box::new(CounterSystem),
            SystemConfig {
                run_condition: RunCondition::FixedInterval(3),
                parallelizable: false,
                phase: None,
            },
        );

        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(engine.tick_count(), 5);
    }

    #[test]
    fn demo_scene_entities_stand_on_non_blocked_tiles() {
        let mut engine = GameEngine::new_demo_scene();
        let entities = engine.render_entities();

        for entity in &entities {
            let (x, y) = entity.position;
            let blocked = engine.tile_map().is_blocked(x as u16, y as u16);
            assert!(
                !blocked,
                "entity at ({}, {}) with sprite {} stands on blocked tile",
                x, y, entity.sprite
            );
        }
    }

    #[test]
    fn render_entities_flip_x_matches_facing() {
        let mut engine = GameEngine::new_with_test_room();

        // Crew facing left (-1, 0) should render flipped horizontally.
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(3, 5),
                crate::game::test_room::Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Facing(-1, 0),
            ),
        );
        // Crew facing right (1, 0) should not be flipped.
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(7, 5),
                crate::game::test_room::Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Facing(1, 0),
            ),
        );

        let entities = engine.render_entities();
        let mut crew: Vec<_> = entities
            .iter()
            .filter(|e| e.sprite == CREW_SPRITE)
            .collect();
        assert_eq!(
            crew.len(),
            2,
            "both crew members should appear in render output"
        );
        crew.sort_by_key(|e| e.position);
        assert_eq!(crew[0].position, (3, 5));
        assert!(crew[0].flip_x, "facing left (-1, 0) sets flip_x");
        assert_eq!(crew[1].position, (7, 5));
        assert!(!crew[1].flip_x, "facing right (1, 0) does not set flip_x");
    }

    #[test]
    fn demo_map_contains_all_7_tile_kinds() {
        let engine = GameEngine::new_demo_scene();
        let mut found = [false; 7];

        for y in 0..engine.tile_map().height() {
            for x in 0..engine.tile_map().width() {
                if let Some(kind) = engine.tile_map().tile(x, y) {
                    match kind {
                        TileKind::Wall => found[0] = true,
                        TileKind::Floor => found[1] = true,
                        TileKind::Door => found[2] = true,
                        TileKind::Airlock => found[3] = true,
                        TileKind::Machine => found[4] = true,
                        TileKind::Storage => found[5] = true,
                        TileKind::Cable => found[6] = true,
                        TileKind::Ground
                        | TileKind::Space
                        | TileKind::Subfloor
                        | TileKind::Lamp => {}
                    }
                }
            }
        }

        for (i, &found_kind) in found.iter().enumerate() {
            assert!(found_kind, "TileKind {:?} not found in demo map", i);
        }
    }

    #[test]
    fn door_opens_when_moved_into() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92) - just north of the Door at (103, 93)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        // First move down into the closed Door at (103, 93) - should open it
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Player should still be at (103, 92) because door was closed
        assert_eq!(engine.player_position(), Some(Position::primary(103, 92)));
        // Door should now be open
        assert!(!engine.tile_map().is_blocked(103, 93));
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Second move down should enter the doorway
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(103, 93)));
    }

    #[test]
    fn airlock_blocks_and_interact_unseals() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (115, 90) - just west of the Airlock at (116, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 115;
                pos.y = 90;
            }
        }

        // Try to move right into the Airlock at (116, 90) - should be blocked
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(115, 90)));
        assert!(engine.tile_map().is_blocked(116, 90));

        // Face right and interact to unseal
        // (facing is already right from the move attempt)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(!engine.tile_map().is_blocked(116, 90));
        assert_eq!(
            engine.tile_map().state(116, 90),
            Some(crate::game::world::TileState::Airlock { sealed: false })
        );

        // Now move right should work
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(116, 90)));
    }

    #[test]
    fn interact_closes_open_door() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92) - just north of the Door at (103, 93)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        // Open the door first
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Interact to close it
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: false })
        );
        assert!(engine.tile_map().is_blocked(103, 93));
    }

    #[test]
    fn interact_cannot_close_door_with_entity_on_it() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        // Open the door
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Place a crew entity on the door tile
        engine.spawn_with_id((crate::game::test_room::Crew, Position::primary(103, 93)));

        // Try to close the door by interacting (facing down)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();

        // Door should remain open because entity is on it
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );
    }

    #[test]
    fn interact_toggles_machine_off_and_on() {
        let mut engine = GameEngine::new_demo_scene();

        // Place player west of the machine at (95, 76), facing right.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 76;
            }
            engine.ecs.entity_mut(player).insert(Facing(1, 0));
        }

        // Machine at (95, 76) starts with no state -> counts as on.
        assert_eq!(engine.tile_map().state(95, 76), None);

        // E -> off
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(95, 76),
            Some(TileState::Machine { on: false })
        );

        // E again -> on
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(95, 76),
            Some(TileState::Machine { on: true })
        );
    }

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
            engine.ecs.entity_mut(player).insert(Facing(1, 0));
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
    fn blocked_move_updates_facing() {
        let mut engine = engine_with_test_room();

        // Player starts at (5,5), facing down by default
        // Try to move left into wall at x=0 - blocked but facing should update
        for _ in 0..5 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }

        // Player at x=1, facing should be left (-1, 0)
        if let Some(player) = engine.player() {
            let facing = engine.ecs.get::<Facing>(player).copied();
            assert_eq!(facing, Some(Facing(-1, 0)));
        }
    }

    #[test]
    fn interact_no_effect_on_floor_or_wall() {
        let mut engine = engine_with_test_room();

        // Player at (5,5), facing down (default)
        // Interact on floor tile at (5,6) - should do nothing
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        let _h1 = engine.canonical_hash();
        engine.tick();
        let h2 = engine.canonical_hash();

        // Hash should only differ by tick_count
        let mut engine2 = engine_with_test_room();
        engine2.tick();
        assert_eq!(h2, engine2.canonical_hash());
    }

    #[test]
    fn demo_scene_door_at_103_93_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        assert_eq!(engine.player_position(), Some(Position::primary(103, 92)));
    }

    #[test]
    fn demo_scene_airlock_at_116_90_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 115;
                pos.y = 90;
            }
        }

        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        assert_eq!(engine.player_position(), Some(Position::primary(115, 90)));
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
    fn save_load_roundtrip_preserves_facing() {
        let mut engine = engine_with_test_room();

        // Move right to set facing
        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        // Verify facing is right
        let facing = engine
            .player()
            .and_then(|p| engine.ecs.get::<Facing>(p).copied());
        assert_eq!(facing, Some(Facing(1, 0)));

        // Save and load
        let state = engine.sim_state();
        let loaded = GameEngine::from_sim_state(&state);

        // Facing should be preserved
        let loaded_facing = loaded
            .player()
            .and_then(|p| loaded.ecs.get::<Facing>(p).copied());
        assert_eq!(loaded_facing, Some(Facing(1, 0)));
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

    // --- Item system tests (acceptance criteria for #72) ---

    #[test]
    fn pickup_wrench_at_70_90_in_demo() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to Wrench at (70, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 70;
                pos.y = 90;
            }
        }

        // PickUp the Wrench (whole stack, by id)
        let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: wrench_id,
            count: u16::MAX,
        });
        engine.tick();

        // Wrench entity should be gone
        let wrench_count = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1)
            .count();
        assert_eq!(
            wrench_count, 0,
            "Wrench entity should be despawned after pickup"
        );

        // Player inventory should have Wrench x1
        let inventory_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().filter(|s| s.is_some()).count())
            .unwrap_or(0);
        assert_eq!(
            inventory_count, 1,
            "Player should have 1 inventory slot filled"
        );

        let wrench_in_inv = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
            })
            .map(|s| s.as_ref().unwrap().stack_count)
            .unwrap_or(0);
        assert_eq!(wrench_in_inv, 1, "Player should have Wrench x1");
    }

    #[test]
    fn pickup_stacks_rations() {
        let mut engine = GameEngine::new_demo_scene();

        // Move to first Ration at (70, 104) - Ration x3
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 70;
                pos.y = 104;
            }
        }
        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration at 70,104");
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: ration_id,
            count: u16::MAX,
        });
        engine.tick();

        // Move to second Ration at (75, 104) - Ration x2
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 75;
                pos.y = 104;
            }
        }
        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration at 75,104");
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: ration_id,
            count: u16::MAX,
        });
        engine.tick();

        // Should have single slot with Ration x5
        let ration_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0);
        assert_eq!(ration_count, 5, "Rations should stack to x5");
    }

    #[test]
    fn drop_and_pickup_wrench() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to Wrench at (70, 90) and pick it up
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

        // Verify Wrench in inventory
        let has_wrench = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| {
                c.inventory
                    .slots
                    .iter()
                    .any(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
            })
            .unwrap_or(false);
        assert!(has_wrench);

        // Record the PersistId of the Wrench in inventory (not directly accessible, but we can check entity count)
        let _item_count_before_drop = engine
            .ecs
            .query::<(Entity, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .count();

        // Drop the Wrench (slot 0)
        engine.enqueue(crate::game::world::PlayerCommand::Drop {
            slot: 0,
            count: u16::MAX,
        });
        engine.tick();

        // Wrench entity should be back on the tile
        let wrench_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
        assert!(wrench_on_tile, "Wrench should be on tile after drop");

        // Inventory should be empty
        let inventory_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inventory_empty, "Inventory should be empty after drop");

        // Pick it up again (it respawned with a new PersistId)
        let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: wrench_id,
            count: u16::MAX,
        });
        engine.tick();

        // Wrench should be back in inventory
        let wrench_back = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| {
                c.inventory
                    .slots
                    .iter()
                    .any(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
            })
            .unwrap_or(false);
        assert!(
            wrench_back,
            "Wrench should be back in inventory after pickup"
        );
    }

    #[test]
    fn pickup_prefers_higher_persist_id() {
        let mut engine = GameEngine::new_demo_scene();

        // Spawn two items on same tile with different PersistIds
        let player = engine.player().unwrap();
        let player_pos = engine.ecs.get::<Position>(player).copied().unwrap();

        // Spawn first item (Wrench) - will get lower PersistId
        let item1 = engine.spawn_with_id((
            Position::primary(player_pos.x, player_pos.y),
            crate::game::item_of_kind(1, 1),
        ));

        // Spawn second item (Wrench) - will get higher PersistId
        let item2 = engine.spawn_with_id((
            Position::primary(player_pos.x, player_pos.y),
            crate::game::item_of_kind(1, 1),
        ));

        // Get their PersistIds
        let pid1 = engine
            .ecs
            .get::<crate::game::world::PersistId>(item1)
            .unwrap()
            .0;
        let pid2 = engine
            .ecs
            .get::<crate::game::world::PersistId>(item2)
            .unwrap()
            .0;
        assert!(pid2 > pid1, "Second item should have higher PersistId");

        // PickUp should take the one with higher PersistId (item2)
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: pid2,
            count: u16::MAX,
        });
        engine.tick();

        // Only one Wrench should remain on tile (the lower PersistId one)
        let remaining_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| {
                pos.x == player_pos.x && pos.y == player_pos.y && item.item_type_id == 1
            })
            .count();
        assert_eq!(
            remaining_on_tile, 1,
            "Lower PersistId item should remain on tile"
        );

        // Inventory should have 1 Wrench
        let inv_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().filter(|s| s.is_some()).count())
            .unwrap_or(0);
        assert_eq!(inv_count, 1);
    }

    #[test]
    fn pickup_full_inventory_no_space_does_nothing() {
        let mut engine = GameEngine::new_demo_scene();

        // Fill player's 10-slot inventory with unique items
        if let Some(player) = engine.player() {
            if let Some(mut inv) = engine
                .ecs
                .get_mut::<crate::game::world::ItemContainer>(player)
            {
                for (i, slot) in inv.inventory.slots.iter_mut().enumerate().take(10) {
                    *slot = Some(crate::game::item_of_kind(100 + i as u16, 1));
                }
            }
        }

        // Move to Wrench at (70, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 70;
                pos.y = 90;
            }
        }

        // Try to PickUp - should fail because inventory is full
        let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: wrench_id,
            count: u16::MAX,
        });
        engine.tick();

        // Wrench should still be on tile
        let wrench_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
        assert!(
            wrench_on_tile,
            "Wrench should remain on tile when inventory full"
        );

        // Inventory should still be full (10 items)
        let inv_filled = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().filter(|s| s.is_some()).count())
            .unwrap_or(0);
        assert_eq!(inv_filled, 10);
    }

    #[test]
    fn pickup_last_stack_empties_ground_and_screen_no_longer_needed() {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();

        // Spawn a stack (count > 1) under the player.
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        let item = crate::game::item_of_kind(4, 5); // Steel Sheet x5
        let entity = engine.spawn_with_id((pos, item));
        let pid = engine
            .ecs
            .get::<crate::game::world::PersistId>(entity)
            .expect("persist id")
            .0;

        // Inventory has room: take the whole stack.
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: pid,
            count: 5,
        });
        engine.tick();

        let snapshot = build_snapshot(&mut engine);
        assert!(
            snapshot.ground_items.is_empty(),
            "ground should be empty after taking the last stack"
        );
        assert!(
            !ui::pick_up_screen_still_needed(&snapshot.ground_items),
            "screen no longer needed once the ground is empty"
        );
    }

    #[test]
    fn pickup_last_stack_failed_keeps_screen_needed() {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();

        // Spawn a stack under the player.
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        let item = crate::game::item_of_kind(4, 5); // Steel Sheet x5
        let entity = engine.spawn_with_id((pos, item));
        let pid = engine
            .ecs
            .get::<crate::game::world::PersistId>(entity)
            .expect("persist id")
            .0;

        // Fill the player's 10-slot inventory so the pick-up cannot succeed.
        if let Some(mut inv) = engine
            .ecs
            .get_mut::<crate::game::world::ItemContainer>(player)
        {
            for slot in inv.inventory.slots.iter_mut().take(10) {
                *slot = Some(crate::game::item_of_kind(100, 1));
            }
        }

        // Pick-up should fail (inventory full): the stack stays on the ground.
        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: pid,
            count: 5,
        });
        engine.tick();

        let snapshot = build_snapshot(&mut engine);
        assert!(
            !snapshot.ground_items.is_empty(),
            "stack should remain on the ground"
        );
        assert!(
            ui::pick_up_screen_still_needed(&snapshot.ground_items),
            "screen still needed while items remain on the ground"
        );
    }

    #[test]
    fn pickup_empty_tile_does_nothing() {
        let mut engine = engine_with_test_room();

        // Player starts at (5,5) with empty tile
        engine.enqueue(crate::game::world::PlayerCommand::PickUp { item: 0, count: 1 });
        engine.tick();

        // Inventory should still be empty
        let inv_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty);
    }

    #[test]
    fn drop_empty_slot_does_nothing() {
        let mut engine = engine_with_test_room();

        // Try to drop from empty slot 0
        engine.enqueue(crate::game::world::PlayerCommand::Drop {
            slot: 0,
            count: u16::MAX,
        });
        engine.tick();

        // No items should be spawned
        let item_count = engine
            .ecs
            .query::<(Entity, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .count();
        assert_eq!(item_count, 0);
    }

    #[test]
    fn drop_out_of_range_slot_does_nothing() {
        let mut engine = engine_with_test_room();

        // Try to drop from out-of-range slot 15 (capacity is 10)
        engine.enqueue(crate::game::world::PlayerCommand::Drop {
            slot: 15,
            count: u16::MAX,
        });
        engine.tick();

        // No items should be spawned
        let item_count = engine
            .ecs
            .query::<(Entity, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .count();
        assert_eq!(item_count, 0);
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
    fn inventory_menu_headless_flow_test() {
        let mut engine = GameEngine::new_demo_scene();

        // Walk onto the Wrench at (70, 90): 20 steps left along the corridor.
        for _ in 0..20 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(
            engine.player_position(),
            Some(Position::primary(70, 90)),
            "player should walk onto the Wrench tile"
        );

        // Pick up the Wrench.
        let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 70,90");
        engine.enqueue(PlayerCommand::PickUp {
            item: wrench_id,
            count: u16::MAX,
        });
        engine.tick();

        // Verify Wrench is in inventory
        let has_wrench = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| {
                c.inventory
                    .slots
                    .iter()
                    .any(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 1)
            })
            .unwrap_or(false);
        assert!(has_wrench);

        // Open an inventory screen and confirm (drop) via InventoryScreen, the
        // function `main.rs` calls while the screen is open. The Wrench has count 1,
        // so Confirm drops the whole stack with no prompt.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.inventory;
        assert!(!rows.is_empty());
        let mut screen = ui::InventoryScreen::open(rows, None);
        match screen.handle(StarstrataInput::Confirm, rows) {
            ui::ScreenEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                engine.tick();
            }
            other => panic!("expected Enqueue(Drop), got {:?}", other),
        }

        // Wrench should be back on player's tile
        let wrench_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .any(|(_, pos, item)| pos.x == 70 && pos.y == 90 && item.item_type_id == 1);
        assert!(wrench_on_tile, "Wrench should be on tile after drop");

        // Inventory should be empty
        let inv_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty, "Inventory should be empty after drop");
    }

    #[test]
    fn inventory_screen_flow_splits_stack() {
        // Acceptance criteria flow test (default build):
        // 1. Walk onto a Ration x5, PickUp, tick.
        // 2. Drive InventoryScreen (Confirm, Left, Left, Confirm), enqueue the
        //    effect, tick.
        // 3. Inventory now has Ration x2, and the tile has 3 rations.
        let mut engine = GameEngine::new_with_test_room();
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

        // Verify Ration x5 in slot 0.
        let ration_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0);
        assert_eq!(ration_count, 5, "player should have Ration x5");

        // 2. Drive the inventory screen: Confirm opens the prompt (value 5),
        //    Left twice (value 3), Confirm drops 3.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.inventory;
        assert!(!rows.is_empty());
        let mut screen = ui::InventoryScreen::open(rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, rows),
            ui::ScreenEffect::None,
            "confirm opens prompt"
        );
        screen.handle(StarstrataInput::Left, rows);
        screen.handle(StarstrataInput::Left, rows);
        match screen.handle(StarstrataInput::Confirm, rows) {
            ui::ScreenEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                engine.tick();
            }
            other => panic!("expected Enqueue(Drop), got {:?}", other),
        }

        // 3. Inventory now has Ration x2, and the tile has 3 rations.
        let ration_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0);
        assert_eq!(
            ration_count, 2,
            "inventory should have Ration x2 after split"
        );

        let rations_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| {
                pos.x == player_pos.x
                    && pos.y == player_pos.y
                    && item.item_type_id == 2
                    && item.stack_count == 3
            })
            .count();
        assert_eq!(
            rations_on_tile, 1,
            "tile should have one Ration x3 stack after split"
        );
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
    fn item_system_drop_split_stack_cases() {
        // Acceptance criteria: with Ration x5 in slot 0,
        // - count 2 leaves x3 in the slot and a ground item with 2;
        // - count 5 and count 99 both empty the slot and drop 5;
        // - count 0 changes nothing.
        fn ration_x5_in_slot_0(engine: &mut GameEngine) {
            let player = engine.player().expect("player");
            let player_pos = engine
                .ecs
                .get::<Position>(player)
                .copied()
                .expect("player position");
            engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
            let ration_id = ground_item_id_at_player(engine, 2).expect("ration on tile");
            engine.enqueue(PlayerCommand::PickUp {
                item: ration_id,
                count: u16::MAX,
            });
            engine.tick();
        }

        fn ration_in_slot(engine: &GameEngine) -> u16 {
            engine
                .player()
                .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
                .and_then(|c| {
                    c.inventory
                        .slots
                        .iter()
                        .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                        .map(|s| s.as_ref().unwrap().stack_count)
                })
                .unwrap_or(0)
        }

        fn ration_on_ground(engine: &mut GameEngine, count: u16) -> u32 {
            engine
                .ecs
                .query::<(Entity, &Position, &crate::game::world::Item)>()
                .iter(&engine.ecs)
                .filter(|(_, _, item)| item.item_type_id == 2 && item.stack_count == count)
                .count() as u32
        }

        // count 2 -> slot keeps x3, ground gets x2
        {
            let mut engine = GameEngine::new_with_test_room();
            ration_x5_in_slot_0(&mut engine);
            assert_eq!(ration_in_slot(&engine), 5);
            engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 2 });
            engine.tick();
            assert_eq!(ration_in_slot(&engine), 3, "slot should keep x3");
            assert_eq!(
                ration_on_ground(&mut engine, 2),
                1,
                "ground should have one x2 stack"
            );
        }

        // count 5 -> slot empty, ground gets x5
        {
            let mut engine = GameEngine::new_with_test_room();
            ration_x5_in_slot_0(&mut engine);
            engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 5 });
            engine.tick();
            assert_eq!(ration_in_slot(&engine), 0, "slot should be empty");
            assert_eq!(
                ration_on_ground(&mut engine, 5),
                1,
                "ground should have one x5 stack"
            );
        }

        // count 99 (more than the stack) -> slot empty, ground gets x5
        {
            let mut engine = GameEngine::new_with_test_room();
            ration_x5_in_slot_0(&mut engine);
            engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 99 });
            engine.tick();
            assert_eq!(ration_in_slot(&engine), 0, "slot should be empty");
            assert_eq!(
                ration_on_ground(&mut engine, 5),
                1,
                "ground should have one x5 stack"
            );
        }

        // count 0 -> nothing changes (inventory and ground untouched)
        {
            let mut engine = GameEngine::new_with_test_room();
            ration_x5_in_slot_0(&mut engine);
            engine.enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 0 });
            engine.tick();
            assert_eq!(ration_in_slot(&engine), 5, "slot still x5");
            assert_eq!(ration_on_ground(&mut engine, 5), 0, "nothing dropped");
        }
    }

    #[test]
    fn pickup_takes_requested_count_from_stack() {
        // Acceptance criteria: Ration x5 on the player's tile.
        // PickUp { count: 2 } leaves Ration x3 in the slot... (ground) and +2 in inventory.
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: ration_id,
            count: 2,
        });
        engine.tick();

        let ration_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0);
        assert_eq!(ration_count, 2, "inventory should have Ration x2");

        let rations_on_ground = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| {
                pos.x == player_pos.x && pos.y == player_pos.y && item.item_type_id == 2
            })
            .map(|(_, _, item)| item.stack_count)
            .collect::<Vec<_>>();
        assert_eq!(
            rations_on_ground,
            vec![3],
            "ground should have one Ration x3 stack"
        );
    }

    #[test]
    fn pickup_limited_by_inventory_space() {
        // Acceptance criteria: with space for only 3, count 5 takes 3 and
        // the ground keeps 2.
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        // Ground: Ration x5.
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");
        // Inventory: Ration x7 in slot 0 (3 space left), rest full of wrenches.
        if let Some(mut inv) = engine
            .player()
            .and_then(|p| engine.ecs.get_mut::<crate::game::world::ItemContainer>(p))
        {
            inv.inventory.slots[0] = Some(crate::game::Item::new(2, 7, 10));
            for i in 1..inv.inventory.capacity {
                inv.inventory.slots[i] = Some(crate::game::Item::new(1, 1, 1));
            }
        }

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: ration_id,
            count: 5,
        });
        engine.tick();

        let ration_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0);
        // Slot 0 had x7, took 3 → x10.
        assert_eq!(ration_count, 10, "slot should be topped up to x10");

        let rations_on_ground = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| {
                pos.x == player_pos.x && pos.y == player_pos.y && item.item_type_id == 2
            })
            .map(|(_, _, item)| item.stack_count)
            .collect::<Vec<_>>();
        assert_eq!(rations_on_ground, vec![2], "ground should keep Ration x2");
    }

    #[test]
    fn pickup_wrong_id_does_nothing() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: 9999,
            count: 2,
        });
        engine.tick();

        // Nothing changed: no inventory, nothing on ground moved.
        let inv_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty, "inventory should be empty");
        let item_count = engine
            .ecs
            .query::<(Entity, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .count();
        assert_eq!(item_count, 1, "ground item should still exist");
    }

    #[test]
    fn pickup_item_on_other_tile_does_nothing() {
        let mut engine = GameEngine::new_with_test_room();
        // Item on a different tile.
        engine.spawn_with_id((Position::primary(7, 7), crate::game::item_of_kind(2, 5)));
        let other_id = engine
            .ecs
            .query::<(
                &crate::game::world::PersistId,
                &Position,
                &crate::game::world::Item,
            )>()
            .iter(&engine.ecs)
            .find_map(|(pid, pos, item)| {
                (pos.x == 7 && pos.y == 7 && item.item_type_id == 2).then_some(pid.0)
            })
            .expect("other tile item");

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: other_id,
            count: 2,
        });
        engine.tick();

        let inv_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty, "inventory should be empty");
        let item_count = engine
            .ecs
            .query::<(Entity, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .count();
        assert_eq!(item_count, 1, "item on other tile untouched");
    }

    #[test]
    fn pickup_count_zero_does_nothing() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: ration_id,
            count: 0,
        });
        engine.tick();

        let inv_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inv_empty, "inventory should be empty");
        let item_count = engine
            .ecs
            .query::<(Entity, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .count();
        assert_eq!(item_count, 1, "ground item should still exist");
    }

    #[test]
    fn ground_items_two_on_tile_one_elsewhere() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        // Two stacks on the player's tile, one elsewhere.
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(1, 1)));
        engine.spawn_with_id((Position::primary(7, 7), crate::game::item_of_kind(2, 3)));

        let rows = engine.ground_items();
        assert_eq!(rows.len(), 2, "only items on the player's tile");
        // Ascending id.
        assert!(rows[0].id < rows[1].id);
        // Names and counts.
        assert_eq!(rows[0].name, "Ration");
        assert_eq!(rows[0].count, 5);
        assert_eq!(rows[0].fits, 5); // empty inventory, space for all
        assert_eq!(rows[1].name, "Wrench");
        assert_eq!(rows[1].count, 1);
        assert_eq!(rows[1].fits, 1);
    }

    #[test]
    fn terminal_pick_up_picks_highest_id_whole_stack() {
        // Terminal-mode behavior: G picks up the whole stack of the highest-id
        // item on the player's tile (count u16::MAX).
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(1, 1)));

        // Mirror the terminal loop: build the snapshot, take the highest id.
        let snapshot = build_snapshot(&mut engine);
        let highest_id = snapshot
            .ground_items
            .iter()
            .map(|row| row.id)
            .max()
            .expect("two items on tile");

        engine.enqueue(crate::game::world::PlayerCommand::PickUp {
            item: highest_id,
            count: u16::MAX,
        });
        engine.tick();

        // The highest-id item is gone; the lower-id item remains.
        let remaining = engine
            .ecs
            .query::<(
                Entity,
                &Position,
                &crate::game::world::Item,
                &crate::game::world::PersistId,
            )>()
            .iter(&engine.ecs)
            .filter(|(_, pos, _, _)| pos.x == player_pos.x && pos.y == player_pos.y)
            .map(|(_, _, item, pid)| (pid.0, item.item_type_id, item.stack_count))
            .collect::<Vec<_>>();
        assert_eq!(remaining.len(), 1, "one item remains on the tile");
        assert_ne!(remaining[0].0, highest_id, "highest-id item was taken");
        assert_eq!(remaining[0].1, 2, "the remaining item is the Ration");
    }

    #[test]
    fn pickup_flow_take_part_of_stack_through_screen() {
        // Acceptance criteria flow test (default build): two stacks on one tile.
        // 1. Pick 2 of the rations through PickUpScreen, enqueue the effect, tick.
        // 2. Check the inventory and the ground.
        // 3. The screen stays open with the updated counts.
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let player_pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
        engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 3)));

        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.ground_items;
        assert_eq!(rows.len(), 2);
        assert!(rows[0].id < rows[1].id, "ascending id");
        // Empty 10-slot inventory: fits = min(count, 100) = count.
        assert_eq!(rows[0].fits, rows[0].count);

        let mut screen = ui::PickUpScreen::open(rows);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, rows),
            ui::PickUpEffect::None,
            "confirm opens prompt"
        );
        // Prompt value starts at fits. Left three times: 5 -> 2.
        for _ in 0..3 {
            screen.handle(StarstrataInput::Left, rows);
        }
        match screen.handle(StarstrataInput::Confirm, rows) {
            ui::PickUpEffect::Enqueue(cmd) => {
                engine.enqueue(cmd);
                engine.tick();
            }
            other => panic!("expected Enqueue(PickUp), got {:?}", other),
        }

        // Inventory now has Ration x2.
        let ration_count = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .and_then(|c| {
                c.inventory
                    .slots
                    .iter()
                    .find(|s| s.as_ref().map(|i| i.item_type_id).unwrap_or(0) == 2)
                    .map(|s| s.as_ref().unwrap().stack_count)
            })
            .unwrap_or(0);
        assert_eq!(ration_count, 2, "inventory should have Ration x2");

        // Ground: first stack now x3, second still x3.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.ground_items;
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r.count == 3));

        // Screen stays open with updated counts when rebuilt.
        let screen2 = ui::PickUpScreen::open(rows);
        assert_eq!(screen2.menu.len, 2);
    }

    #[test]
    fn inventory_menu_clamping_test() {
        // Test clamping: with selected = 2 and len dropping to 2, selection becomes 1
        let mut menu = ui::MenuState::new(5);
        menu.selected = 2;
        menu.len = 2; // len drops to 2
        assert_eq!(menu.selected, 2); // Still 2 before clamping
                                      // Simulate clamping logic
        if menu.selected >= menu.len && menu.len > 0 {
            menu.selected = menu.len - 1;
        }
        assert_eq!(menu.selected, 1); // Clamped to 1
    }

    #[test]
    fn route_input_blocks_movement_when_menu_open() {
        // While menu is open, held movement keys don't move the player
        // Test through route_input
        assert_eq!(ui::route_input(true, StarstrataInput::Up), ui::Route::Menu);
        assert_eq!(
            ui::route_input(true, StarstrataInput::Down),
            ui::Route::Menu
        );
        assert_eq!(
            ui::route_input(true, StarstrataInput::Left),
            ui::Route::Menu
        );
        assert_eq!(
            ui::route_input(true, StarstrataInput::Right),
            ui::Route::Menu
        );

        // When closed, movement goes to game
        assert_eq!(ui::route_input(false, StarstrataInput::Up), ui::Route::Game);
    }

    #[test]
    fn item_sprite_maps_item_types() {
        assert_eq!(item_sprite(1), WRENCH_SPRITE);
        assert_eq!(item_sprite(2), RATION_SPRITE);
        assert_eq!(item_sprite(3), BATTERY_SPRITE);
        assert_eq!(item_sprite(99), ITEM_SPRITE);
        assert_eq!(item_sprite(0), ITEM_SPRITE);
    }

    #[test]
    fn render_entities_uses_item_sprite_by_type() {
        // Item type 3 (Battery) renders as BATTERY_SPRITE.
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::Item::new(3, 1, 5)));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&BATTERY_SPRITE),
            "battery renders as BATTERY_SPRITE"
        );
    }

    #[test]
    fn render_entities_unknown_item_type_falls_back_to_item_sprite() {
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::Item::new(99, 1, 1)));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&ITEM_SPRITE),
            "unknown item renders as ITEM_SPRITE"
        );
    }

    #[test]
    fn render_entities_crew_engineer_uses_engineer_sprite() {
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((
            pos,
            crate::game::test_room::Crew,
            crate::game::world::CrewRole(crate::game::routine::CrewRole::Engineer),
        ));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&ENGINEER_SPRITE),
            "engineer crew renders as ENGINEER_SPRITE"
        );
    }

    #[test]
    fn render_entities_crew_without_role_uses_crew_sprite() {
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::test_room::Crew));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&CREW_SPRITE),
            "role-less crew renders as CREW_SPRITE"
        );
    }

    // ---- Crew movement tests (issue #86) ----

    fn crew_at(engine: &mut GameEngine, x: u16, y: u16) -> bool {
        engine
            .ecs
            .query::<(&Position, &Crew)>()
            .iter(&engine.ecs)
            .any(|(pos, _)| pos.x == x && pos.y == y)
    }

    fn crew_path(engine: &mut GameEngine) -> Option<Vec<(u16, u16)>> {
        engine
            .ecs
            .query::<(&Path, &Crew)>()
            .iter(&engine.ecs)
            .next()
            .map(|(path, _)| path.0.iter().map(|s| s.xy()).collect())
    }

    fn crew_entity_at(engine: &mut GameEngine, x: u16, y: u16) -> Option<Entity> {
        engine
            .ecs
            .query::<(Entity, &Position, &Crew)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _)| {
                if pos.x == x && pos.y == y {
                    Some(e)
                } else {
                    None
                }
            })
    }

    fn set_crew_path(engine: &mut GameEngine, x: u16, y: u16, path: Vec<(u16, u16)>) {
        if let Some(e) = crew_entity_at(engine, x, y) {
            if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
                p.0 = path
                    .into_iter()
                    .map(|(x, y)| Position::primary(x, y))
                    .collect();
            }
        }
    }

    fn crew_facing(engine: &mut GameEngine) -> Option<(i8, i8)> {
        engine
            .ecs
            .query::<(&Facing, &Crew)>()
            .iter(&engine.ecs)
            .next()
            .map(|(facing, _)| (facing.0, facing.1))
    }

    fn spawn_crew_at(engine: &mut GameEngine, x: u16, y: u16) {
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(x, y),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 3 },
                StepCooldown(0),
                OpenedDoor(None),
                Facing(0, 1),
            ),
        );
    }

    #[test]
    fn crew_moves_along_path_at_speed_3() {
        let mut engine = GameEngine::new_with_test_room();
        let crew_x = 3;
        let crew_y = 5;
        spawn_crew_at(&mut engine, crew_x, crew_y);

        // Path: two steps to the right.
        set_crew_path(
            &mut engine,
            crew_x,
            crew_y,
            vec![(crew_x + 1, crew_y), (crew_x + 2, crew_y)],
        );

        // StepCooldown(0): move immediately on tick 1.
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 1, crew_y),
            "moved after tick 1"
        );
        // Ticks 2-3: cooldown 2->1->0, no move.
        for _ in 0..2 {
            engine.tick();
            assert!(crew_at(&mut engine, crew_x + 1, crew_y), "still at x+1");
            assert!(!crew_at(&mut engine, crew_x + 2, crew_y), "not at x+2 yet");
        }
        // Tick 4: cooldown 0 -> move to (x+2, y).
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 2, crew_y),
            "moved to x+2 after tick 4"
        );
        // Stays put after that (path empty).
        engine.tick();
        assert!(crew_at(&mut engine, crew_x + 2, crew_y), "stays at x+2");
    }

    #[test]
    fn crew_moves_every_tick_at_speed_1() {
        let mut engine = GameEngine::new_with_test_room();
        let crew_x = 3;
        let crew_y = 5;

        // Spawn crew with speed 1 (ticks_per_step = 1).
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(crew_x, crew_y),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Facing(0, 1),
            ),
        );

        // Path: three steps to the right.
        set_crew_path(
            &mut engine,
            crew_x,
            crew_y,
            vec![
                (crew_x + 1, crew_y),
                (crew_x + 2, crew_y),
                (crew_x + 3, crew_y),
            ],
        );

        // StepCooldown(0): move immediately on tick 1.
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 1, crew_y),
            "moved after tick 1"
        );
        // With speed 1 (ticks_per_step = 1), cooldown = 0, so move every tick.
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 2, crew_y),
            "moved to x+2 after tick 2"
        );
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 3, crew_y),
            "moved to x+3 after tick 3"
        );
        // Path empty, stays put.
        engine.tick();
        assert!(crew_at(&mut engine, crew_x + 3, crew_y), "stays at x+3");
    }

    #[test]
    fn crew_processing_ordered_by_persist_id() {
        let mut engine = GameEngine::new_with_test_room();

        // Spawn crew B first (lower PersistId), then crew A (higher PersistId).
        // Both get the same path. Final positions should be identical regardless
        // of spawn order because processing is by PersistId.
        let pos_a = (3, 5);
        let pos_b = (7, 5);

        // Spawn B first
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(pos_b.0, pos_b.1),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Facing(0, 1),
            ),
        );
        let persist_b = engine
            .ecs
            .query::<(&crate::game::world::PersistId, &Crew)>()
            .iter(&engine.ecs)
            .map(|(pid, _)| pid.0)
            .max()
            .unwrap();

        // Spawn A
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(pos_a.0, pos_a.1),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Facing(0, 1),
            ),
        );
        let persist_a = engine
            .ecs
            .query::<(&crate::game::world::PersistId, &Crew)>()
            .iter(&engine.ecs)
            .map(|(pid, _)| pid.0)
            .max()
            .unwrap();

        assert!(persist_a > persist_b);

        // Give each crew its own path: move right 1.
        if let Some(e) = crew_entity_at(&mut engine, pos_a.0, pos_a.1) {
            if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
                p.0.push(Position::primary(pos_a.0 + 1, pos_a.1));
            }
        }
        if let Some(e) = crew_entity_at(&mut engine, pos_b.0, pos_b.1) {
            if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
                p.0.push(Position::primary(pos_b.0 + 1, pos_b.1));
            }
        }

        engine.tick();

        // Both should have moved right by 1 (speed 1)
        assert!(crew_at(&mut engine, pos_a.0 + 1, pos_a.1), "crew A moved");
        assert!(crew_at(&mut engine, pos_b.0 + 1, pos_b.1), "crew B moved");
    }

    #[test]
    fn crew_door_flow_through_closed_door() {
        let mut engine = GameEngine::new_demo_scene();

        // Spawn a crew just west of the closed Door at (103, 93).
        spawn_crew_at(&mut engine, 102, 90);

        // Path from (102, 90) to (103, 100) goes through the closed Door at (103, 93).
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        assert!(
            path.contains(&(103, 93)),
            "path must go through the closed Door at (103, 93)"
        );

        // Set the crew's path.
        set_crew_path(&mut engine, 102, 90, path.clone());

        // Door is initially closed.
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door starts closed"
        );

        // Tick until the crew arrives at (103, 100), recording door state.
        let crew_entity = crew_entity_at(&mut engine, 102, 90).expect("crew at spawn");
        let mut door_opened = false;
        let mut crew_stepped_on_door = false;
        let mut crew_stepped_past_door = false;
        for _ in 0..1000 {
            let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
            if crew_pos == Some((103, 93)) {
                crew_stepped_on_door = true;
            }
            if crew_stepped_on_door && crew_pos == Some((103, 94)) {
                crew_stepped_past_door = true;
            }
            if crew_pos == Some((103, 100)) {
                break;
            }
            engine.tick();
            let state = engine.tile_map().state(103, 93);
            if state == Some(TileState::Door { open: true }) {
                door_opened = true;
            }
        }

        assert!(door_opened, "door should open while crew stands next to it");
        assert!(crew_stepped_on_door, "crew should step onto the door tile");
        assert!(crew_stepped_past_door, "crew should step past the door");
        assert!(
            crew_at(&mut engine, 103, 100),
            "crew should arrive at (103, 100)"
        );
        // Door should be closed again afterward.
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door should close after crew passes"
        );
        // OpenedDoor should be None (no door left to close).
        let opened = engine.ecs.get::<OpenedDoor>(crew_entity).map(|od| od.0);
        assert!(
            matches!(opened, None | Some(None)),
            "OpenedDoor should be None after door closes"
        );
    }

    #[test]
    fn crew_door_player_blocks_close() {
        let mut engine = GameEngine::new_demo_scene();

        // Spawn a crew just west of the closed Door at (103, 93).
        spawn_crew_at(&mut engine, 102, 90);
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        set_crew_path(&mut engine, 102, 90, path);

        // Move the player onto the door tile (103, 93).
        let player = engine.player().expect("player exists");
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::primary(103, 93));

        // Tick until the crew reaches the door tile (next to player).
        let crew_entity = crew_entity_at(&mut engine, 102, 90).expect("crew at spawn");
        for _ in 0..100 {
            engine.tick();
            let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
            if crew_pos == Some((102, 93)) {
                // Crew is next to the door, door should be open
                break;
            }
        }

        // Door should be open (crew opened it).
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "door should be open when crew reaches it"
        );

        // Player stands on the door; crew tries to close but can't.
        // Door should stay open while player is on it.
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "door stays open while player stands on it"
        );

        // Move the player off the door.
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::primary(103, 92));

        // Tick until door closes.
        for _ in 0..20 {
            engine.tick();
            if engine.tile_map().state(103, 93) == Some(TileState::Door { open: false }) {
                break;
            }
        }
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door should close after player leaves"
        );
    }

    #[test]
    fn crew_player_opened_door_stays_open() {
        let mut engine = GameEngine::new_demo_scene();

        // Player opens the door at (103, 93) via Interact.
        let player = engine.player().expect("player exists");
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::primary(102, 93));
        engine.ecs.entity_mut(player).insert(Facing(1, 0));
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "player opened the door"
        );

        // Spawn a crew west of the door with a path through it.
        spawn_crew_at(&mut engine, 102, 90);
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        set_crew_path(&mut engine, 102, 90, path);

        // Crew walks through the player-opened door.
        for _ in 0..100 {
            engine.tick();
            if crew_at(&mut engine, 103, 100) {
                break;
            }
        }
        assert!(crew_at(&mut engine, 103, 100), "crew walked through door");
        // Door stays open (player opened it, crew doesn't close it).
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "player-opened door stays open after crew passes"
        );
    }

    #[test]
    fn crew_path_cleared_when_tile_becomes_wall() {
        let mut engine = GameEngine::new_with_test_room();
        spawn_crew_at(&mut engine, 3, 5);

        // Path: move right to (4, 5).
        set_crew_path(&mut engine, 3, 5, vec![(4, 5)]);

        // Tick once to start moving.
        engine.tick();
        assert!(crew_at(&mut engine, 4, 5), "crew moved to (4, 5)");

        // Now make (5, 5) a wall while crew is at (4, 5) with path to (5, 5).
        // Give crew a path to (5, 5).
        set_crew_path(&mut engine, 4, 5, vec![(5, 5)]);
        engine
            .tile_map_mut()
            .set_tile(5, 5, TileKind::Wall)
            .expect("set wall");

        // Cooldown is 3 after the move; tick until it expires and the path
        // check runs.
        for _ in 0..4 {
            engine.tick();
        }
        let path = crew_path(&mut engine);
        assert_eq!(path, Some(vec![]), "path cleared when tile becomes wall");
        // Crew should not have moved into the wall.
        assert!(crew_at(&mut engine, 4, 5), "crew did not move into wall");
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

    #[test]
    fn crew_facing_updates_on_step() {
        let mut engine = GameEngine::new_with_test_room();
        spawn_crew_at(&mut engine, 5, 5);

        // Path: step left to (4, 5).
        set_crew_path(&mut engine, 5, 5, vec![(4, 5)]);

        // Tick until the crew moves left.
        for _ in 0..5 {
            engine.tick();
        }
        assert!(crew_at(&mut engine, 4, 5), "crew moved left");
        assert_eq!(
            crew_facing(&mut engine),
            Some((-1, 0)),
            "crew facing left after stepping left"
        );
    }

    #[test]
    fn crew_can_enter_door_open_and_closed() {
        let mut map = TileMap::filled(5, 5, TileKind::Floor);
        map.set_tile(2, 2, TileKind::Door).unwrap();
        // Closed door: crew can enter.
        assert!(
            crew_can_enter(&map, 2, 2),
            "closed door is passable for crew"
        );
        // Open door: crew can enter.
        map.set_state(2, 2, TileState::Door { open: true }).unwrap();
        assert!(crew_can_enter(&map, 2, 2), "open door is passable for crew");
        // Wall: cannot enter.
        map.set_tile(1, 2, TileKind::Wall).unwrap();
        assert!(!crew_can_enter(&map, 1, 2), "wall is not passable");
        // Out of bounds: cannot enter.
        assert!(!crew_can_enter(&map, 5, 2), "out of bounds is not passable");
    }

    // ---- Crew routine acceptance tests (issue #87) ----

    /// Test that the routine table is valid: every home/work in DEMO_ROUTINES
    /// passes crew_can_enter, and find_path from home to work is Some.
    #[test]
    fn crew_routine_validate_demo_routines() {
        let engine = GameEngine::new_demo_scene();
        assert!(
            crate::game::routine::validate_demo_routines(engine.tile_map()),
            "all demo routines must be valid"
        );
    }

    /// Test that at tick 0, the 4 crew are at their bunks (home positions).
    #[test]
    fn crew_at_bunks_at_tick_0() {
        let mut engine = GameEngine::new_demo_scene();
        // Crew 0: Engineer, home (67, 74)
        // Crew 1: Engineer, home (71, 74)
        // Crew 2: Quartermaster, home (75, 74)
        // Crew 3: Quartermaster, home (79, 74)
        let crew_positions: Vec<(u16, u16)> = engine
            .ecs
            .query::<(&Position, &Crew)>()
            .iter(&engine.ecs)
            .map(|(pos, _)| (pos.x, pos.y))
            .collect();
        assert_eq!(crew_positions.len(), 4);
        assert!(
            crew_positions.contains(&(67, 74)),
            "crew 0 at home (67, 74)"
        );
        assert!(
            crew_positions.contains(&(71, 74)),
            "crew 1 at home (71, 74)"
        );
        assert!(
            crew_positions.contains(&(75, 74)),
            "crew 2 at home (75, 74)"
        );
        assert!(
            crew_positions.contains(&(79, 74)),
            "crew 3 at home (79, 74)"
        );
    }

    /// Test that crew #2 (Quartermaster, work at (72, 102)) reaches storage
    /// within WANDER_RADIUS of work spot after path_len * 3 + 30 ticks.
    #[test]
    fn crew_2_reaches_storage() {
        let mut engine = GameEngine::new_demo_scene();
        // Crew 2 is at index 2 (0-based), home (75, 74), work (72, 102), phase Work, 150 ticks
        // Find crew 2 entity
        let crew_entity = engine
            .ecs
            .query::<(Entity, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _, routine)| {
                if routine.def_index == 2 && pos.x == 75 && pos.y == 74 {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("crew 2 at home");

        // Calculate path from home to work
        let path = find_path(engine.tile_map(), (75, 74), (72, 102)).expect("path exists");
        let path_len = path.len();
        // Time = path_len * 3 (ticks_per_step) + 30 (buffer)
        let ticks_to_arrive = path_len * 3 + 30;

        // Run ticks
        for _ in 0..ticks_to_arrive {
            engine.tick();
        }

        // Verify crew 2 is within WANDER_RADIUS of work spot (72, 102)
        let crew_pos = engine
            .ecs
            .get::<Position>(crew_entity)
            .expect("crew position");
        let dx = crew_pos.x as i32 - 72;
        let dy = crew_pos.y as i32 - 102;
        let dist = dx.abs() + dy.abs();
        assert!(
            dist <= crate::game::routine::WANDER_RADIUS as i32,
            "crew 2 should be within WANDER_RADIUS of (72, 102), was at ({}, {}) dist={}",
            crew_pos.x,
            crew_pos.y,
            dist
        );
        // Print path length for final comment
        println!(
            "crew_2_reaches_storage: path_len={}, ticks_to_arrive={}",
            path_len, ticks_to_arrive
        );
    }

    /// Test that crew #0 (Engineer, work at (95, 79)) reaches engineering
    /// within WANDER_RADIUS of work spot, then phase flips to Home at tick 300,
    /// and is back at bunk within radius after 580 ticks.
    #[test]
    fn crew_0_work_then_home_cycle() {
        let mut engine = GameEngine::new_demo_scene();
        // Crew 0: def_index=0, home (67, 74), work (95, 79), phase Work, 300 ticks
        let crew_entity = engine
            .ecs
            .query::<(Entity, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _, routine)| {
                if routine.def_index == 0 && pos.x == 67 && pos.y == 74 {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("crew 0 at home");

        // Path from home (67, 74) to work (95, 79)
        let path_to_work =
            find_path(engine.tile_map(), (67, 74), (95, 79)).expect("path to work exists");
        let path_len_to_work = path_to_work.len();
        let ticks_to_work = path_len_to_work * 3 + 30;

        // Run until crew reaches work
        for _ in 0..ticks_to_work {
            engine.tick();
        }

        // Verify at work (within WANDER_RADIUS of (95, 79))
        let crew_pos = engine
            .ecs
            .get::<Position>(crew_entity)
            .expect("crew position");
        let dx = crew_pos.x as i32 - 95;
        let dy = crew_pos.y as i32 - 79;
        let dist = dx.abs() + dy.abs();
        assert!(
            dist <= crate::game::routine::WANDER_RADIUS as i32,
            "crew 0 should be within WANDER_RADIUS of work (95, 79), was at ({}, {}) dist={}",
            crew_pos.x,
            crew_pos.y,
            dist
        );

        // Phase should still be Work (300 ticks, we used ~path_len*3+30 which should be < 300)
        let routine = engine.ecs.get::<Routine>(crew_entity).expect("routine");
        assert_eq!(
            routine.phase,
            crate::game::routine::Phase::Work,
            "phase should be Work"
        );

        // Now run until phase flip (300 total ticks from start)
        // We already ran ticks_to_work, need to run 300 - ticks_to_work more
        let remaining_to_flip = 300 - ticks_to_work;
        for _ in 0..remaining_to_flip {
            engine.tick();
        }

        // Phase should now be Home
        let routine = engine.ecs.get::<Routine>(crew_entity).expect("routine");
        assert_eq!(
            routine.phase,
            crate::game::routine::Phase::Home,
            "phase should flip to Home at tick 300"
        );

        // Path from work (95, 79) to home (67, 74)
        let path_to_home =
            find_path(engine.tile_map(), (95, 79), (67, 74)).expect("path to home exists");
        let path_len_to_home = path_to_home.len();
        let ticks_to_home = path_len_to_home * 3 + 30;

        // Run until crew reaches home (total ~580 ticks from start)
        for _ in 0..ticks_to_home {
            engine.tick();
        }

        // Verify crew 0 is within WANDER_RADIUS of home (67, 74)
        let crew_pos = engine
            .ecs
            .get::<Position>(crew_entity)
            .expect("crew position");
        let dx = crew_pos.x as i32 - 67;
        let dy = crew_pos.y as i32 - 74;
        let dist = dx.abs() + dy.abs();
        assert!(
            dist <= crate::game::routine::WANDER_RADIUS as i32,
            "crew 0 should be within WANDER_RADIUS of home (67, 74), was at ({}, {}) dist={}",
            crew_pos.x,
            crew_pos.y,
            dist
        );

        println!("crew_0_work_then_home_cycle: path_to_work_len={}, path_to_home_len={}, ticks_to_work={}, ticks_to_home={}",
                 path_len_to_work, path_len_to_home, ticks_to_work, ticks_to_home);
    }

    /// Test that crew #0 passes through the engineering doorway at (103, 87).
    #[test]
    fn crew_0_passes_engineering_doorway() {
        let mut engine = GameEngine::new_demo_scene();
        let crew_entity = engine
            .ecs
            .query::<(Entity, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _, routine)| {
                if routine.def_index == 0 && pos.x == 67 && pos.y == 74 {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("crew 0 at home");

        // Track if crew passes through (103, 87)
        let mut passed_doorway = false;
        let path_to_work = find_path(engine.tile_map(), (67, 74), (95, 79)).expect("path exists");

        // Run until crew reaches work
        for _ in 0..path_to_work.len() * 3 + 30 {
            let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
            if crew_pos == Some((103, 87)) {
                passed_doorway = true;
            }
            engine.tick();
        }

        assert!(
            passed_doorway,
            "crew 0 should pass through engineering doorway at (103, 87)"
        );
    }

    /// Test that wandering stays inside the room over 3000 ticks.
    #[test]
    fn crew_wandering_stays_in_room() {
        let mut engine = GameEngine::new_demo_scene();
        // Run 3000 ticks and verify all crew stay in their phase's room WHEN IDLE (wandering).
        // When walking (Path non-empty), they transit through the corridor.
        for _ in 0..3000 {
            engine.tick();
            let crew: Vec<(u64, Position, Routine)> = engine
                .ecs
                .query::<(&PersistId, &Position, &Crew, &Routine)>()
                .iter(&engine.ecs)
                .map(|(pid, pos, _, routine)| (pid.0, *pos, routine.clone()))
                .collect();

            for (persist_id, pos, routine) in crew {
                // Get the path separately to check if idle.
                let path = engine
                    .ecs
                    .query::<(&PersistId, &Path)>()
                    .iter(&engine.ecs)
                    .find_map(|(pid, p)| {
                        if pid.0 == persist_id {
                            Some(p.0.clone())
                        } else {
                            None
                        }
                    });
                // Only check room containment when idle (Path is empty or None).
                // When Path is non-empty, crew are walking between rooms via the corridor.
                if path.is_none() || path.as_ref().unwrap().is_empty() {
                    let def = &crate::game::routine::DEMO_ROUTINES[routine.def_index as usize];
                    let room = crate::game::routine::routine_room(def, routine.phase);
                    // Check crew is inside their phase's room
                    assert!(
                        pos.x >= room.min.0
                            && pos.x <= room.max.0
                            && pos.y >= room.min.1
                            && pos.y <= room.max.1,
                        "crew {} left room while idle: pos=({}, {}), room=({:?})",
                        persist_id,
                        pos.x,
                        pos.y,
                        room
                    );
                }
            }
        }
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

    /// Test that the closed door at (103, 93) stays closed over 3000 ticks
    /// (no crew route through sealed SE room).
    #[test]
    fn sealed_door_stays_closed_3000_ticks() {
        let mut engine = GameEngine::new_demo_scene();

        // Verify door at (103, 93) is initially closed
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door at (103, 93) starts closed"
        );

        // Run 3000 ticks
        for _ in 0..3000 {
            engine.tick();
            // Door should remain closed
            let state = engine.tile_map().state(103, 93);
            assert_eq!(
                state,
                Some(TileState::Door { open: false }),
                "door at (103, 93) should stay closed, got {:?}",
                state
            );
        }
    }

    /// Test that 3000 ticks run in under 2 seconds.
    #[test]
    fn crew_3000_ticks_under_2_seconds() {
        let mut engine = GameEngine::new_demo_scene();
        let start = std::time::Instant::now();
        for _ in 0..3000 {
            engine.tick();
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "3000 ticks took {:?}, should be under 2 seconds",
            elapsed
        );
    }

    /// Test crew facing: a crew member stepping left ends with Facing(-1, 0).
    #[test]
    fn crew_facing_left_step() {
        let mut engine = GameEngine::new_with_test_room();
        spawn_crew_at(&mut engine, 5, 5);
        // Path: step left to (4, 5)
        set_crew_path(&mut engine, 5, 5, vec![(4, 5)]);

        // Tick until the crew moves left (speed 3: tick 1 moves, ticks 2-3 cooldown, tick 4 moves if path not empty)
        for _ in 0..5 {
            engine.tick();
        }
        assert!(crew_at(&mut engine, 4, 5), "crew moved left");
        let facing = crew_facing(&mut engine);
        assert_eq!(
            facing,
            Some((-1, 0)),
            "crew facing left after stepping left, got {:?}",
            facing
        );
    }

    // --- Construction simulation tests (ticket #121) ---

    #[test]
    fn items_456_exist() {
        assert_eq!(
            *crate::game::items::item_kind(4).unwrap(),
            crate::game::items::ItemKind {
                id: 4,
                name: "Steel Sheet",
                max_stack: 20,
            }
        );
        assert_eq!(
            *crate::game::items::item_kind(5).unwrap(),
            crate::game::items::ItemKind {
                id: 5,
                name: "Cable Coil",
                max_stack: 20,
            }
        );
        assert_eq!(
            *crate::game::items::item_kind(6).unwrap(),
            crate::game::items::ItemKind {
                id: 6,
                name: "Machine Parts",
                max_stack: 5,
            }
        );
    }

    #[test]
    fn demo_has_three_new_stacks() {
        let mut engine = GameEngine::new_demo_scene();
        let stacks: Vec<(u16, u16)> = engine
            .ecs
            .query::<(&Position, &Item)>()
            .iter(&engine.ecs)
            .filter(|(pos, _)| pos.x == 70 && pos.y == 106)
            .map(|(_, i)| (i.item_type_id, i.stack_count))
            .collect();
        assert!(stacks.contains(&(4, 20)));
        let stacks: Vec<(u16, u16)> = engine
            .ecs
            .query::<(&Position, &Item)>()
            .iter(&engine.ecs)
            .filter(|(pos, _)| pos.x == 75 && pos.y == 106)
            .map(|(_, i)| (i.item_type_id, i.stack_count))
            .collect();
        assert!(stacks.contains(&(5, 10)));
        let stacks: Vec<(u16, u16)> = engine
            .ecs
            .query::<(&Position, &Item)>()
            .iter(&engine.ecs)
            .filter(|(pos, _)| pos.x == 80 && pos.y == 106)
            .map(|(_, i)| (i.item_type_id, i.stack_count))
            .collect();
        assert!(stacks.contains(&(6, 3)));
    }

    #[test]
    fn site_options_floor_variety() {
        let engine = GameEngine::new_with_test_room();
        // Floor at (1,1) inside the room.
        let opts = crate::game::construction::site_options(engine.tile_map(), 1, 1);
        assert_eq!(
            opts,
            vec![
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Wall
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Door
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Airlock
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Machine
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Storage
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Cable
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Lamp
                ),
                crate::game::construction::SiteAction::Deconstruct,
            ]
        );
    }

    #[test]
    fn site_options_bare_space_subfloor_only() {
        let mut engine = GameEngine::new_with_test_room();
        engine
            .tile_map_mut()
            .set_tile(1, 1, TileKind::Space)
            .expect("set space");
        let opts = crate::game::construction::site_options(engine.tile_map(), 1, 1);
        assert_eq!(
            opts,
            vec![crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Subfloor
            )]
        );
    }

    #[test]
    fn place_site_ignored_when_materials_missing() {
        let mut engine = GameEngine::new_with_test_room();
        // Wall costs 1 Steel Sheet; player inventory empty.
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        // Nothing changed: no site at player+down, inventory empty.
        let pos = engine.player_position().unwrap();
        let site_exists = engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .any(|(p, _)| p.x == pos.x && p.y == pos.y);
        assert!(!site_exists, "no site placed without materials");
    }

    #[test]
    fn place_site_build_wall_finishes_after_20_work_ticks() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give the player a Steel Sheet (kind 4, count 1).
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        // Face down, place Wall site at (5, 6) (player is at (5,5)).
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .any(|(p, _)| p.x == 5 && p.y == 6),
            "site placed at (5,6)"
        );
        // Inventory should now be empty.
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        assert!(
            container.inventory.slots.iter().all(|s| s.is_none()),
            "cost removed"
        );
        // Start working: E on faced site.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_some());
        // Work 19 more ticks (20 total incl. the one started above): total
        // working ticks = 20 -> finishes.
        for _ in 0..19 {
            engine.tick();
        }
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built after 20 working ticks"
        );
        // No site remains.
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "site removed when finished"
        );
    }

    fn place_and_work_site(
        engine: &mut GameEngine,
        player: bevy_ecs::entity::Entity,
        _x: u16,
        _y: u16,
        action: crate::game::construction::SiteAction,
        ticks: u16,
    ) {
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite { action });
        engine.tick();
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_some());
        for _ in 0..ticks.saturating_sub(1) {
            engine.tick();
        }
    }

    #[test]
    fn deconstruct_wall_gives_floor_keeps_subfloor_and_refunds_sheet() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Floor at (5,6) with subfloor flag, then turn into a Wall.
        let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Floor),
            "wall deconstructs to floor"
        );
        assert!(
            engine.tile_map().has_subfloor(5, 6),
            "subfloor flag still set"
        );
        // +1 Steel Sheet in inventory.
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
        // Site gone.
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "site removed"
        );
    }

    #[test]
    fn floor_deconstruct_gives_subfloor_when_flag_set() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Subfloor),
            "floor deconstructs to subfloor when flag set"
        );
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn floor_deconstruct_gives_ground_on_ground_underlay() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Floor with no subfloor flag, underlay Ground.
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Ground),
            "floor deconstructs to ground underlay"
        );
        assert!(!engine.tile_map().has_subfloor(5, 6));
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn subfloor_deconstruct_gives_space_clears_flag() {
        // Map with underlay Space.
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        map.set_underlay(Underlay::Space);
        let _ = map.set_subfloor(5, 6, true);
        let _ = map.set_tile(5, 6, TileKind::Subfloor);
        let mut engine = GameEngine::new(map);
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Space),
            "subfloor deconstructs to space underlay"
        );
        assert!(!engine.tile_map().has_subfloor(5, 6), "flag cleared");
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn cancel_site_removes_site_no_refund_for_deconstruct() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Turn (5,6) into a Wall so deconstruct is valid, place a deconstruct site.
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Deconstruct,
        });
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .any(|(p, _)| p.x == 5 && p.y == 6),
            "deconstruct site placed"
        );
        // Cancel it.
        engine.enqueue(crate::game::world::PlayerCommand::CancelSite);
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "deconstruct site removed"
        );
        // No refund: inventory still empty.
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        assert!(
            container.inventory.slots.iter().all(|s| s.is_none()),
            "deconstruct cancel refunds nothing"
        );
    }

    #[test]
    fn cancel_site_refunds_build_cost() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give the player a Steel Sheet.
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
        // Cancel: site removed, sheet refunded.
        engine.enqueue(crate::game::world::PlayerCommand::CancelSite);
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "build site removed"
        );
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "build cost refunded");
    }

    #[test]
    fn full_inventory_refund_drops_overflow_on_player_tile() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Fill all 10 inventory slots with Wrenches (max_stack 1 each).
        let mut container = engine
            .ecs
            .get_mut::<crate::game::world::ItemContainer>(player)
            .unwrap();
        for slot in container.inventory.slots.iter_mut() {
            *slot = Some(crate::game::world::Item::new(1, 1, 1));
        }
        // Deconstruct a Wall that refunds 1 Steel Sheet: inventory full → dropped on player tile.
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        let pos = engine.player_position().unwrap();
        // Player at (5,5), target wall at (5,6) facing down.
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        // A Steel Sheet item entity should now be on the player's tile (5,5).
        let dropped = engine
            .ecs
            .query::<(&Position, &Item, &crate::game::world::PersistId)>()
            .iter(&engine.ecs)
            .any(|(p, item, _)| p.x == pos.x && p.y == pos.y && item.item_type_id == 4);
        assert!(dropped, "overflow dropped on player's tile");
    }

    #[test]
    fn wall_site_waits_at_20_while_crew_on_tile_then_finishes() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Player at (5,5) facing down; Wall site at (5,6) (empty).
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
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .any(|(p, _)| p.x == 5 && p.y == 6),
            "site placed at (5,6)"
        );
        // Start working (now auto-starts on PlaceSite; Interact re-inserts WorkingOn).
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        // Work to progress 19. With auto-start: tick 1 (place) = progress 1, tick 2 (interact) = 2.
        // Need 17 more ticks to reach 19 (2 + 17 = 19).
        for _ in 0..17 {
            engine.tick();
        }
        // Spawn a crew member on (5,6).
        engine.spawn_with_id((
            crate::game::test_room::Crew,
            Position::primary(5, 6),
            crate::game::world::Path(vec![]),
            crate::game::world::MoveSpeed { ticks_per_step: 1 },
            crate::game::world::StepCooldown(0),
            crate::game::world::OpenedDoor(None),
            crate::game::world::Facing(0, 1),
        ));
        // One more tick: progress hits 20 but crew is on the tile → waits.
        engine.tick();
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Floor),
            "wall not built while crew on tile"
        );
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_some());
        // Crew leaves (move to (9, 6)).
        engine
            .ecs
            .query::<(&mut Position, &crate::game::test_room::Crew)>()
            .iter_mut(&mut engine.ecs)
            .for_each(|(mut pos, _)| pos.x = 9);
        // Next tick: finishes.
        engine.tick();
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built after crew leaves"
        );
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
    }

    #[test]
    fn e_on_faced_door_without_site_still_toggles() {
        let mut engine = GameEngine::new_demo_scene();
        // Place player just north of the door at (103, 93), facing down.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }
        // No site on the door: E toggles it.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "door toggled open by E"
        );
        // No WorkingOn component.
        let player = engine.player().unwrap();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
    }

    #[test]
    fn deconstruct_machine_updates_power_status() {
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        for x in 2..=6 {
            let _ = map.set_tile(x, 5, TileKind::Cable);
        }
        let _ = map.set_tile(4, 4, TileKind::Machine);
        let mut engine = GameEngine::new(map);
        let player = setup_test_room(&mut engine.ecs);
        // Reposition player at (4,3) facing down so Interact targets (4,4).
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 4;
            pos.y = 3;
        }
        engine
            .ecs
            .entity_mut(player)
            .insert(crate::game::world::Facing(0, 1));
        engine.set_player(player);
        // Reactor next to cable powers the machine.
        engine.ecs.spawn((
            Position::primary(4, 6),
            crate::game::world::Decoration { kind: 1 },
        ));
        engine.tick();
        assert!(engine.power_status().powered.contains(&(4, 4)));
        // Deconstruct the machine → Floor.
        place_and_work_site(
            &mut engine,
            player,
            4,
            4,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(4, 4),
            Some(TileKind::Floor),
            "machine deconstructed to floor"
        );
        // Next tick: power updates, machine no longer powered.
        engine.tick();
        assert!(!engine.power_status().powered.contains(&(4, 4)));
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
    fn move_interrupts_work_keeps_progress() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Player at (5,5) facing down; Wall site at (5,6).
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
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        // Work 4 ticks: progress 5.
        for _ in 0..4 {
            engine.tick();
        }
        // A move interrupts: progress kept (5), WorkingOn removed.
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
        // Reposition to face the site again (a turn-only isn't a command, so
        // set position/facing directly as other tests do).
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 5;
            pos.y = 5;
        }
        engine
            .ecs
            .entity_mut(player)
            .insert(crate::game::world::Facing(0, 1));
        // Resume working: progress continues from 5.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        for _ in 0..14 {
            engine.tick();
        }
        // Total working ticks = 5 + 1 + 14 = 20 → wall built.
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built after 20 working ticks split by a move"
        );
    }

    #[test]
    fn ground_items_move_off_tile_that_becomes_wall() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Drop a Wrench on (5,6), then build a Wall there.
        let wrench = crate::game::items::item_of_kind(1, 1);
        engine.spawn_with_id((Position::primary(5, 6), wrench));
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
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        for _ in 0..19 {
            engine.tick();
        }
        // Tile is now Wall; the wrench moved to nearest walkable non-Space tile.
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built"
        );
        let wrench_moved = engine
            .ecs
            .query::<(&Position, &Item)>()
            .iter(&engine.ecs)
            .any(|(p, item)| item.item_type_id == 1 && !(p.x == 5 && p.y == 6));
        assert!(wrench_moved, "wrench moved off the wall tile");
    }

    // ---- Review additions for #121 ----

    fn give(engine: &mut GameEngine, player: Entity, kind: u16, count: u16) {
        let item = crate::game::items::item_of_kind(kind, count);
        let _ = engine
            .ecs
            .get_mut::<ItemContainer>(player)
            .unwrap()
            .inventory
            .add_item(item);
    }

    fn held(engine: &GameEngine, player: Entity, kind: u16) -> u16 {
        engine
            .ecs
            .get::<ItemContainer>(player)
            .unwrap()
            .inventory
            .slots
            .iter()
            .flatten()
            .filter(|i| i.item_type_id == kind)
            .map(|i| i.stack_count)
            .sum()
    }

    fn sites_at(engine: &mut GameEngine, x: u16, y: u16) -> usize {
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .filter(|(p, _)| p.x == x && p.y == y)
            .count()
    }

    fn site_progress(engine: &mut GameEngine, x: u16, y: u16) -> Option<u16> {
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .find(|(p, _)| p.x == x && p.y == y)
            .map(|(_, s)| s.progress)
    }

    #[test]
    fn each_of_the_8_builds_finishes_with_the_right_tile_state_and_cost() {
        use crate::game::construction::{structure_cost, SiteAction, Structure};
        // (structure, tile under the site, expected kind, expected state, expected subfloor)
        let cases = [
            (
                Structure::Subfloor,
                TileKind::Space,
                TileKind::Subfloor,
                None,
                true,
            ),
            (
                Structure::Floor,
                TileKind::Ground,
                TileKind::Floor,
                None,
                false,
            ),
            (
                Structure::Wall,
                TileKind::Floor,
                TileKind::Wall,
                None,
                false,
            ),
            (
                Structure::Door,
                TileKind::Floor,
                TileKind::Door,
                Some(TileState::Door { open: false }),
                false,
            ),
            (
                Structure::Airlock,
                TileKind::Floor,
                TileKind::Airlock,
                Some(TileState::Airlock { sealed: true }),
                false,
            ),
            (
                Structure::Machine,
                TileKind::Floor,
                TileKind::Machine,
                None,
                false,
            ),
            (
                Structure::Storage,
                TileKind::Floor,
                TileKind::Storage,
                None,
                false,
            ),
            (
                Structure::Cable,
                TileKind::Floor,
                TileKind::Cable,
                None,
                false,
            ),
        ];
        for (structure, under, kind, state, subfloor) in cases {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            engine.tile_map_mut().set_tile(5, 6, under).unwrap();
            give(&mut engine, player, 4, 20);
            give(&mut engine, player, 5, 20);
            give(&mut engine, player, 6, 5);
            place_and_work_site(&mut engine, player, 5, 6, SiteAction::Build(structure), 20);
            assert_eq!(
                engine.tile_map().tile(5, 6),
                Some(kind),
                "{structure:?} tile"
            );
            assert_eq!(engine.tile_map().state(5, 6), state, "{structure:?} state");
            assert_eq!(
                engine.tile_map().has_subfloor(5, 6),
                subfloor,
                "{structure:?} subfloor flag"
            );
            assert_eq!(sites_at(&mut engine, 5, 6), 0, "{structure:?} site removed");
            for (item, full) in [(4u16, 20u16), (5, 20), (6, 5)] {
                let spent: u16 = structure_cost(structure)
                    .iter()
                    .filter(|(id, _)| *id == item)
                    .map(|(_, n)| *n)
                    .sum();
                assert_eq!(
                    held(&engine, player, item),
                    full - spent,
                    "{structure:?} cost of item {item}"
                );
            }
        }
    }

    #[test]
    fn place_site_ignored_when_action_not_valid_for_tile() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 5);
        // (5, 6) is Floor, and a Subfloor can only go on Ground or Space.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Subfloor),
        });
        engine.tick();
        assert_eq!(sites_at(&mut engine, 5, 6), 0);
        assert_eq!(held(&engine, player, 4), 5, "nothing taken");
    }

    #[test]
    fn place_site_ignored_when_a_site_already_exists() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 5);
        for _ in 0..2 {
            engine.enqueue(PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            });
            engine.tick();
        }
        assert_eq!(sites_at(&mut engine, 5, 6), 1);
        assert_eq!(held(&engine, player, 4), 4, "charged once");
    }

    #[test]
    fn place_site_ignored_when_crew_or_reactor_on_tile() {
        use crate::game::construction::{SiteAction, Structure};
        for blocker in ["crew", "reactor"] {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            give(&mut engine, player, 4, 5);
            if blocker == "crew" {
                spawn_crew_at(&mut engine, 5, 6);
            } else {
                crate::game::spawn_with_id(
                    &mut engine.ecs,
                    (
                        Position::primary(5, 6),
                        crate::game::world::Decoration { kind: 1 },
                    ),
                );
            }
            engine.enqueue(PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            });
            engine.tick();
            assert_eq!(sites_at(&mut engine, 5, 6), 0, "{blocker} blocks placement");
            assert_eq!(held(&engine, player, 4), 5, "{blocker}: nothing taken");
        }
    }

    #[test]
    fn waiting_site_stays_at_progress_20() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1);
        spawn_crew_at(&mut engine, 4, 6);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        engine.enqueue(PlayerCommand::Interact);
        for _ in 0..30 {
            // Keep the crew member standing on the site.
            engine
                .ecs
                .query::<(&mut Position, &Crew)>()
                .iter_mut(&mut engine.ecs)
                .for_each(|(mut pos, _)| *pos = Position::primary(5, 6));
            engine.tick();
        }
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
        assert_eq!(site_progress(&mut engine, 5, 6), Some(20));
    }

    #[test]
    fn end_to_end_pickup_place_and_finish_wall() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1); // Steel Sheet x1
                                         // Player faces down: the faced tile (5, 6) is Floor.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        assert_eq!(sites_at(&mut engine, 5, 6), 1, "site placed");
        // Work on the site with E for enough ticks to reach progress 20.
        engine.enqueue(PlayerCommand::Interact);
        for _ in 0..25 {
            engine.tick();
        }
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "site finished into a Wall"
        );
        assert_eq!(sites_at(&mut engine, 5, 6), 0, "site removed on finish");
    }

    // --- Review additions for #132: tests for auto-start work on site placement ---

    #[test]
    fn place_site_starts_work_without_interact() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give the player a Steel Sheet (kind 4, count 1).
        give(&mut engine, player, 4, 1);
        // Player at (5,5) facing down, place Wall site at (5,6).
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        // Site placed and work auto-started (progress 1 on placement tick).
        assert_eq!(site_progress(&mut engine, 5, 6), Some(1));
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        // No Interact enqueued - just keep ticking.
        for _ in 0..19 {
            engine.tick();
        }
        // After 20 working ticks total (1 from placement + 19 more), wall is built.
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        // WorkingOn removed on finish.
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        // Verify no Interact was ever in the input buffer (it was never enqueued).
        // The test only enqueued PlaceSite, so this is implicit.
    }

    #[test]
    fn face_turns_in_place_without_moving() {
        let mut engine = GameEngine::new_with_test_room();
        let start = engine.player_position().unwrap();
        engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
        engine.tick();
        assert_eq!(
            engine.player_position(),
            Some(start),
            "turning doesn't move"
        );
        assert_eq!(engine.player_facing(), Some(Facing::left()));
    }

    #[test]
    fn face_ignores_a_non_unit_direction() {
        let mut engine = GameEngine::new_with_test_room();
        let before = engine.player_facing();
        engine.enqueue(PlayerCommand::Face { dx: 1, dy: 1 });
        engine.enqueue(PlayerCommand::Face { dx: 0, dy: 0 });
        engine.tick();
        engine.tick();
        assert_eq!(engine.player_facing(), before);
        assert_eq!(engine.queued_intents(), 0, "bad turns are still consumed");
    }

    #[test]
    fn face_does_not_use_up_the_tick() {
        // A turn followed by a move both happen in one tick.
        let mut engine = GameEngine::new_with_test_room();
        let start = engine.player_position().unwrap();
        engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(
            engine.player_position(),
            Some(Position::primary(start.x + 1, start.y))
        );
        assert_eq!(engine.player_facing(), Some(Facing::right()));
        assert_eq!(engine.queued_intents(), 0);
    }

    #[test]
    fn face_away_stops_work_and_turning_back_does_not_resume() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1);
        // Player at (5,5) facing down: Wall site at (5,6), work auto-starts.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));

        // Turning to the direction already faced keeps working.
        engine.enqueue(PlayerCommand::Face { dx: 0, dy: 1 });
        engine.tick();
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(6));

        // Turning away stops the work; the site keeps its progress.
        engine.enqueue(PlayerCommand::Face { dx: 1, dy: 0 });
        engine.tick();
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(6));

        // Turning back doesn't resume by itself...
        engine.enqueue(PlayerCommand::Face { dx: 0, dy: 1 });
        for _ in 0..3 {
            engine.tick();
        }
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(6));

        // ...E (Interact) does.
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(7));
    }

    #[test]
    fn player_action_reports_build_progress_until_done() {
        use crate::game::construction::{SiteAction, Structure};
        use crate::game::{PlayerAction, PlayerActionKind};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        assert_eq!(engine.player_action(), None, "idle player has no action");
        give(&mut engine, player, 4, 1);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        for _ in 0..13 {
            engine.tick();
        }
        let action = engine.player_action().expect("building");
        assert_eq!(
            action,
            PlayerAction {
                kind: PlayerActionKind::Build(Structure::Wall),
                progress: 13,
                total: 20,
            }
        );
        assert_eq!(action.percent(), 65);
        for _ in 0..7 {
            engine.tick();
        }
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        assert_eq!(
            engine.player_action(),
            None,
            "a finished build ends the action"
        );
    }

    #[test]
    fn player_action_reports_what_is_deconstructed() {
        use crate::game::construction::SiteAction;
        use crate::game::PlayerActionKind;
        let mut engine = GameEngine::new_with_test_room();
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        let action = engine.player_action().expect("deconstructing");
        assert_eq!(action.kind, PlayerActionKind::Deconstruct(TileKind::Wall));
        assert_eq!(action.progress, 1);
    }

    #[test]
    fn player_action_ends_when_the_player_moves_or_turns_away() {
        use crate::game::construction::{SiteAction, Structure};
        for stop in [
            PlayerCommand::Face { dx: 1, dy: 0 },
            PlayerCommand::Move(MoveIntent::left()),
        ] {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            give(&mut engine, player, 4, 1);
            engine.enqueue(PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            });
            engine.tick();
            assert!(engine.player_action().is_some());
            engine.enqueue(stop);
            engine.tick();
            assert_eq!(engine.player_action(), None, "{stop:?} ends the action");
        }
    }

    #[test]
    fn save_load_roundtrip_preserves_queued_face() {
        let mut engine = GameEngine::new_with_test_room();
        engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
        let state = engine.sim_state();
        let mut loaded = GameEngine::from_sim_state(&state);
        assert_eq!(loaded.queued_intents(), 1);
        loaded.tick();
        assert_eq!(loaded.player_facing(), Some(Facing::left()));
    }

    #[test]
    fn place_deconstruct_site_starts_work_without_interact() {
        use crate::game::construction::SiteAction;
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Turn (5,6) into a Wall with subfloor so deconstruct gives Floor + refund.
        let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        // Place deconstruct site - no materials needed.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        // Site placed and work auto-started (progress 1 on placement tick).
        assert_eq!(site_progress(&mut engine, 5, 6), Some(1));
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        // No Interact enqueued - just keep ticking.
        for _ in 0..19 {
            engine.tick();
        }
        // After 20 working ticks total, deconstruct finishes.
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
        assert!(engine.tile_map().has_subfloor(5, 6), "subfloor kept");
        // WorkingOn removed on finish.
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        // +1 Steel Sheet refunded.
        assert_eq!(held(&engine, player, 4), 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn rejected_place_site_keeps_existing_work() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give Steel Sheet for the first Wall site.
        give(&mut engine, player, 4, 1);
        // Place Wall site at (5,6) and work 3 ticks (progress 4: 1 placement + 3 work).
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick(); // placement tick: progress 1
        for _ in 0..3 {
            engine.tick(); // 3 work ticks: progress 2, 3, 4
        }
        assert_eq!(site_progress(&mut engine, 5, 6), Some(4));
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        // Now enqueue a failing PlaceSite (Build Machine with no Machine Parts).
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Machine),
        });
        engine.tick(); // placement fails, but existing work continues
                       // WorkingOn should still be at (5,6) (the Wall site).
        let working_on = engine.ecs.get::<WorkingOn>(player).expect("WorkingOn kept");
        assert_eq!(working_on.0, 5);
        assert_eq!(working_on.1, 6);
        // Progress should have continued (now 5).
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));
        // No new Machine site should exist.
        assert_eq!(sites_at(&mut engine, 5, 6), 1); // Only the Wall site
                                                    // Machine site not placed at all (invalid action for Floor anyway, but also rejected due to missing materials)
                                                    // Verify by checking no site at another tile - actually Machine can't go on Floor either per site_options,
                                                    // but the key assertion is the existing work wasn't disturbed.
    }

    #[test]
    fn move_pauses_auto_work_and_e_resumes() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give Steel Sheet for Wall site.
        give(&mut engine, player, 4, 1);
        // Place Wall site at (5,6) - auto-starts work.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick(); // placement tick: progress 1 (WorkSystem runs after PlaceSiteSystem)
                       // Work 4 more ticks (total 5 working ticks: 1 auto + 4 explicit).
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));
        // Move right (away from site) - this pauses work, keeps progress.
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        // WorkingOn removed, progress stays at 5.
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));
        // Move back to (5,5) and face down toward the site.
        // (MoveIntent::left would set facing left; we need facing down.)
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 5;
            pos.y = 5;
        }
        engine
            .ecs
            .entity_mut(player)
            .insert(crate::game::world::Facing(0, 1));
        // Resume working with E (Interact).
        engine.enqueue(PlayerCommand::Interact);
        engine.tick(); // progress 6 (Interact re-inserts WorkingOn, WorkSystem increments)
                       // Work 14 more ticks (total working ticks = 5 + 1 + 14 = 20).
        for _ in 0..14 {
            engine.tick();
        }
        // Wall built after 20 working ticks total.
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    }

    /// A second, empty grid beside the test room's, as a ship would be.
    fn add_second_grid(engine: &mut GameEngine) -> GridId {
        engine.grids.spawn_grid(
            TileMap::filled(8, 8, TileKind::Floor),
            GridTransform {
                x: 3 << 16,
                y: -(5 << 16),
                angle: 0x4000,
            },
            false,
        )
    }

    #[test]
    fn something_on_another_grid_does_not_block_building_here() {
        let mut engine = GameEngine::new_with_test_room();
        let ship = add_second_grid(&mut engine);
        // A reactor on the ship at the same tile numbers as the faced tile.
        engine.ecs.spawn((
            Position::new(ship, 5, 6),
            crate::game::world::Decoration { kind: 1 },
        ));
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        let sites = engine.construction_sites();
        assert_eq!(sites.len(), 1, "the site is placed: {sites:?}");
        assert_eq!((sites[0].0, sites[0].1), (5, 6));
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
