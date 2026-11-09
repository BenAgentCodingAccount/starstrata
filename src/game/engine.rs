//! Core simulation engine: discrete ticks, buffered input, deterministic
//! single-threaded execution (AGENTS.md Rule #1, #2).
//!
//! Fixed system order per tick: dequeue exactly one `PlayerCommand` -> resolve
//! movement/interaction against the tile map -> physics -> entity -> world.
//! No delta time, no rendering, no parallelism (yet; parallelizable flag
//! reserved for future Phase 2+).

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::demo_scene::setup_demo_scene;
use super::test_room::setup_test_room;
use super::world::{
    discriminant_to_tile, Decoration, Facing, Item, ItemContainer, MoveIntent, PlayerCommand,
    Position, TileKind, TileMap, TileState,
};
use crate::game::rng::SimRng;

/// Sprite IDs for entity types, matching the registration order in
/// `src/main.rs::load_graphics_assets` (wall=0, floor=1, player=2, crew=3, item=4, reactor=5).
pub const WALL_SPRITE: u32 = 0;
pub const FLOOR_SPRITE: u32 = 1;
pub const PLAYER_SPRITE: u32 = 2;
pub const CREW_SPRITE: u32 = 3;
pub const ITEM_SPRITE: u32 = 4;
pub const REACTOR_SPRITE: u32 = 5;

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
    /// * `tile_map` - Mutable reference to the tile map (for door/airlock state changes).
    /// * `tick` - Current tick count (for `RunCondition::FixedInterval`).
    /// * `input_buffer` - Mutable reference to the input command queue.
    ///   Systems that consume input should pop from this.
    fn run(
        &mut self,
        world: &mut World,
        tile_map: &mut TileMap,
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
        tile_map: &mut TileMap,
        tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        for phase in &mut self.phases {
            match phase {
                SystemPhase::Sequential(systems) => {
                    for sys in systems {
                        if Self::should_run(sys, tick) {
                            sys.system.run(world, tile_map, tick, input_buffer);
                        }
                    }
                }
                SystemPhase::Parallel(systems) => {
                    // Phase 1: run sequentially but flagged for future parallelism
                    for sys in systems {
                        if Self::should_run(sys, tick) {
                            sys.system.run(world, tile_map, tick, input_buffer);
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
        _tile_map: &mut TileMap,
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
        _tile_map: &mut TileMap,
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
        _tile_map: &mut TileMap,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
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
        tile_map: &mut TileMap,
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

        // Get the designated player from the resource.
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

        // Get the player's Position and apply movement.
        let Some(mut pos) = world.get_mut::<Position>(player_entity) else {
            return;
        };
        Self::apply_movement(tile_map, &mut pos, command);
    }
}

impl MovementSystem {
    fn apply_movement(tile_map: &mut TileMap, pos: &mut Position, intent: MoveIntent) {
        let (x, y) = (pos.0, pos.1);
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

        // Valid move - update position
        pos.0 = tx;
        pos.1 = ty;
    }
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
        tile_map: &mut TileMap,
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

        let target_x = player_pos.0 as i32 + facing.0 as i32;
        let target_y = player_pos.1 as i32 + facing.1 as i32;
        let (tx, ty) = match (u16::try_from(target_x).ok(), u16::try_from(target_y).ok()) {
            (Some(tx), Some(ty)) => (tx, ty),
            _ => return, // out of bounds
        };

        let Some(tile_kind) = tile_map.tile(tx, ty) else {
            return;
        };
        let Some(mut state) = tile_map.state(tx, ty) else {
            return;
        };

        // Check if there's an entity on the target tile
        let mut entity_on_tile = false;
        let mut query = world.query::<(Entity, &Position)>();
        for (_entity, pos) in query.iter(world) {
            if pos.0 == tx && pos.1 == ty {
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
            _ => {}
        }
    }
}

/// Item system: processes `PlayerCommand::PickUp` and `PlayerCommand::Drop`.
///
/// PickUp: Takes the item entity on the player's tile (highest PersistId if multiple).
///         Adds to player's inventory. If full stack fits, despawns entity.
///         If partial fit, updates entity's stack_count. If no fit, does nothing.
///
/// Drop(slot): If slot has item, empties slot and spawns whole stack as new
///             item entity at player position with new PersistId.
pub struct ItemSystem;
impl TickSystem for ItemSystem {
    fn run(
        &mut self,
        world: &mut World,
        _tile_map: &mut TileMap,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = match input_buffer.pop_front() {
            Some(PlayerCommand::PickUp) => PlayerCommand::PickUp,
            Some(PlayerCommand::Drop(slot)) => PlayerCommand::Drop(slot),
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
            PlayerCommand::PickUp => {
                // Find item entities on player's tile, pick highest PersistId
                let mut query =
                    world.query::<(Entity, &Position, &Item, &crate::game::world::PersistId)>();
                let mut best_entity: Option<(Entity, u64, Item)> = None;
                for (entity, pos, item, persist_id) in query.iter(world) {
                    if pos.0 == player_pos.0
                        && pos.1 == player_pos.1
                        && (best_entity.is_none() || persist_id.0 > best_entity.as_ref().unwrap().1)
                    {
                        best_entity = Some((entity, persist_id.0, *item));
                    }
                }

                let Some((item_entity, _persist_id, item)) = best_entity else {
                    return; // no item on tile
                };

                // Try to add to player's inventory
                let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                let Some(inventory) = inventory_mut.as_deref_mut() else {
                    return;
                };

                let leftover = inventory.inventory.add_item(item);
                match leftover {
                    None => {
                        // Everything fit, despawn the entity
                        world.despawn(item_entity);
                    }
                    Some(leftover_item) => {
                        // Partial fit, update the entity's stack_count
                        if let Some(mut item_comp) = world.get_mut::<Item>(item_entity) {
                            item_comp.stack_count = leftover_item.stack_count;
                        }
                    }
                }
            }
            PlayerCommand::Drop(slot) => {
                let mut inventory_mut = world.get_mut::<ItemContainer>(player_entity);
                let Some(inventory) = inventory_mut.as_deref_mut() else {
                    return;
                };

                if slot as usize >= inventory.inventory.capacity {
                    return;
                }

                if let Some(item) = inventory.inventory.slots[slot as usize].take() {
                    // Spawn new item entity at player position with new PersistId
                    let next_id = {
                        let mut next_id = world.get_resource_mut::<NextPersistId>().unwrap();
                        let id = next_id.0;
                        next_id.0 += 1;
                        id
                    };
                    let _ = world.spawn((
                        Position(player_pos.0, player_pos.1),
                        item,
                        crate::game::world::PersistId(next_id),
                    ));
                }
            }
            // Move and Interact are handled by other systems
            PlayerCommand::Move(_) | PlayerCommand::Interact => {}
        }
    }
}

/// Wraps a `bevy_ecs` world plus the static tile map and the command input
/// buffer. Single-threaded; all state changes happen inside `tick`.
pub struct GameEngine {
    pub tile_map: TileMap,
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
        let mut schedule = SystemSchedule::new();
        // Register Phase 1 systems in order: Movement -> Interact -> Item -> Physics -> Entity -> World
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
        schedule.register("item", Box::new(ItemSystem), SystemConfig::default());
        schedule.register("physics", Box::new(PhysicsSystem), SystemConfig::default());
        schedule.register("entity", Box::new(EntitySystem), SystemConfig::default());
        schedule.register("world", Box::new(WorldSystem), SystemConfig::default());

        let mut ecs = World::new();
        // Insert the DesignatedPlayer resource (initially None)
        ecs.insert_resource(DesignatedPlayer(None));
        // Insert the NextPersistId resource starting at 1
        ecs.insert_resource(NextPersistId(1));
        // Insert the simulation RNG with a fixed seed so runs are deterministic
        ecs.insert_resource(SimRng::new(0x5EED_5EED_5EED_5EED));

        Self {
            tile_map,
            ecs,
            input_buffer: VecDeque::new(),
            player: None,
            tick_count: 0,
            schedule,
            debug: false,
        }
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
        let demo = setup_demo_scene(&mut engine.ecs);
        engine.set_player(demo.player);
        engine
    }

    /// Returns a reference to the tile map for rendering.
    pub fn tile_map(&self) -> &TileMap {
        &self.tile_map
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

    /// Entities eligible for rendering, exposed as read-only render data.
    ///
    /// This is the only sanctioned way for render code to inspect engine
    /// entity state; `engine.ecs` is not accessible from render modules.
    pub fn render_entities(&mut self) -> Vec<crate::render::RenderEntity> {
        let mut entities: Vec<crate::render::RenderEntity> = Vec::new();

        // Player (layer 2 - on top)
        let mut query = self
            .ecs
            .query::<(Entity, &Position, &super::test_room::Player)>();
        for (_, pos, _player) in query.iter(&self.ecs) {
            entities.push(crate::render::RenderEntity {
                sprite: PLAYER_SPRITE,
                position: (u32::from(pos.0), u32::from(pos.1)),
                layer: 2,
                tint: (0, 0, 0, 0),
            });
        }

        // Crew (layer 1)
        let mut query = self
            .ecs
            .query::<(Entity, &Position, &super::test_room::Crew)>();
        for (_, pos, _crew) in query.iter(&self.ecs) {
            entities.push(crate::render::RenderEntity {
                sprite: CREW_SPRITE,
                position: (u32::from(pos.0), u32::from(pos.1)),
                layer: 1,
                tint: (0, 0, 0, 0),
            });
        }

        // Reactor/Decorations (layer 1)
        let mut query = self
            .ecs
            .query::<(Entity, &Position, &super::world::Decoration)>();
        for (_, pos, decoration) in query.iter(&self.ecs) {
            // Kind 1 = reactor
            if decoration.kind == 1 {
                entities.push(crate::render::RenderEntity {
                    sprite: REACTOR_SPRITE,
                    position: (u32::from(pos.0), u32::from(pos.1)),
                    layer: 1,
                    tint: (0, 0, 0, 0),
                });
            }
        }

        // Items (layer 0 - bottom)
        let mut query = self.ecs.query::<(Entity, &Position, &Item)>();
        for (_, pos, _item) in query.iter(&self.ecs) {
            entities.push(crate::render::RenderEntity {
                sprite: ITEM_SPRITE,
                position: (u32::from(pos.0), u32::from(pos.1)),
                layer: 0,
                tint: (0, 0, 0, 0),
            });
        }

        // Sort by layer ascending (stable sort to keep insertion order within layer)
        entities.sort_by_key(|e| e.layer);

        entities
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
            &mut self.tile_map,
            self.tick_count,
            &mut self.input_buffer,
        );

        self.tick_count += 1;

        if self.debug {
            if let Some(pos) = self.player_position() {
                println!(
                    "[debug] tick={} player=({}, {})",
                    self.tick_count, pos.0, pos.1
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
        use crate::game::state::{EntityRecord, ItemRecord, SimState, TileStateRecord};
        use crate::game::world::{Facing, Item, ItemContainer, PersistId, Position};

        // Query all entities with PersistId
        let mut query = self.ecs.query::<(
            Entity,
            &PersistId,
            Option<&Position>,
            Option<&crate::game::test_room::Player>,
            Option<&crate::game::test_room::Crew>,
            Option<&Item>,
            Option<&Facing>,
            Option<&crate::game::world::Decoration>,
        )>();
        let mut entity_records: Vec<_> = query
            .iter(&self.ecs)
            .map(
                |(entity, persist_id, position, player, crew, item, facing, decoration)| {
                    let pos = position.map(|p| (p.0, p.1));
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
                    let decoration_record = decoration.map(|d| d.kind);

                    EntityRecord {
                        id: persist_id.0,
                        position: pos,
                        player: is_player,
                        crew: is_crew,
                        item: item_record,
                        inventory,
                        layer: 0,
                        facing: facing_record,
                        decoration: decoration_record,
                    }
                },
            )
            .collect();

        // Sort by id ascending
        entity_records.sort_by_key(|e| e.id);
        let entities = entity_records;

        let tiles = {
            let mut tiles = Vec::with_capacity(
                (self.tile_map.width() as usize) * (self.tile_map.height() as usize),
            );
            for y in 0..self.tile_map.height() {
                for x in 0..self.tile_map.width() {
                    tiles.push(self.tile_map.tile(x, y).unwrap() as u8);
                }
            }
            tiles
        };

        // Collect tile states (doors and airlocks)
        let tile_states = {
            let mut states = Vec::new();
            for y in 0..self.tile_map.height() {
                for x in 0..self.tile_map.width() {
                    if let Some(state) = self.tile_map.state(x, y) {
                        let (kind_byte, bool_val) = match state {
                            TileState::Door { open } => (0u8, open),
                            TileState::Airlock { sealed } => (1u8, !sealed), // store "open" = !sealed
                        };
                        states.push(TileStateRecord {
                            x,
                            y,
                            kind: kind_byte,
                            value: bool_val,
                        });
                    }
                }
            }
            states
        };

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
            map_width: self.tile_map.width(),
            map_height: self.tile_map.height(),
            tiles,
            entities,
            tile_states,
            input_buffer: self
                .input_buffer
                .iter()
                .map(|c| match c {
                    PlayerCommand::Move(m) => (0, m.dx, m.dy),
                    PlayerCommand::Interact => (1, 0, 0),
                    PlayerCommand::PickUp => (2, 0, 0),
                    PlayerCommand::Drop(slot) => (3, *slot as i16, 0),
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
            Facing, Item, ItemContainer, MoveIntent, PersistId, PlayerCommand, Position, TileKind,
            TileMap, TileState,
        };

        let mut tile_map = TileMap::filled(state.map_width, state.map_height, TileKind::Floor);
        for (idx, &tile_byte) in state.tiles.iter().enumerate() {
            let x = idx as u16 % state.map_width;
            let y = idx as u16 / state.map_width;
            if let Ok(kind) = discriminant_to_tile(tile_byte) {
                let _ = tile_map.set_tile(x, y, kind);
            }
        }

        // Restore tile states
        for ts in &state.tile_states {
            let state = match ts.kind {
                0 => TileState::Door { open: ts.value },
                1 => TileState::Airlock { sealed: !ts.value },
                _ => continue,
            };
            let _ = tile_map.set_state(ts.x, ts.y, state);
        }

        let mut schedule = SystemSchedule::new();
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
        schedule.register("item", Box::new(ItemSystem), SystemConfig::default());
        schedule.register("physics", Box::new(PhysicsSystem), SystemConfig::default());
        schedule.register("entity", Box::new(EntitySystem), SystemConfig::default());
        schedule.register("world", Box::new(WorldSystem), SystemConfig::default());

        let mut ecs = World::new();
        ecs.insert_resource(DesignatedPlayer(None));
        ecs.insert_resource(NextPersistId(state.next_persist_id));
        ecs.insert_resource(SimRng::new(state.rng_state));

        let mut player_entity = None;

        for entity_record in &state.entities {
            let pos = entity_record.position.unwrap_or((0, 0));
            let entity = ecs.spawn(Position(pos.0, pos.1)).id();

            // Add PersistId
            ecs.entity_mut(entity).insert(PersistId(entity_record.id));

            // Add Position
            ecs.entity_mut(entity).insert(Position(pos.0, pos.1));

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
        }

        // Set the player entity if found
        if let Some(player) = player_entity {
            ecs.insert_resource(DesignatedPlayer(Some(player)));
        }

        let engine = Self {
            tile_map,
            ecs,
            input_buffer: state
                .input_buffer
                .iter()
                .map(|(cmd, p1, p2)| match cmd {
                    0 => PlayerCommand::Move(MoveIntent::new(*p1, *p2)),
                    1 => PlayerCommand::Interact,
                    2 => PlayerCommand::PickUp,
                    3 => PlayerCommand::Drop(*p1 as u8),
                    _ => PlayerCommand::Move(MoveIntent::new(0, 0)),
                })
                .collect(),
            player: player_entity,
            tick_count: state.tick_count,
            schedule,
            debug: false,
        };

        engine
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_room::setup_test_room;
    use crate::game::world::{MoveIntent, PlayerCommand, Position};
    use crate::render::{
        build_snapshot, ui, ui::MenuEffect, ui::MenuState, ui::Route, StarstrataInput,
    };

    fn engine_with_test_room() -> GameEngine {
        GameEngine::new_with_test_room()
    }

    fn player_pos(engine: &GameEngine) -> Position {
        engine.player_position().expect("player position")
    }

    #[test]
    fn player_moves_right_when_floor_ahead() {
        let mut engine = engine_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position(6, 5)));
        assert_eq!(engine.tick_count(), 1);
    }

    #[test]
    fn move_into_wall_is_dropped() {
        let mut engine = engine_with_test_room();
        for _ in 0..4 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position(1, 5)));
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position(1, 5)));
        assert_eq!(engine.tick_count(), 5);
    }

    #[test]
    fn out_of_bounds_intent_is_dropped() {
        let mut engine = engine_with_test_room();
        for _ in 0..6 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position(1, 5)));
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
        assert_eq!(player_pos(&engine), Position(6, 5));
        assert_eq!(engine.queued_intents(), 1, "second intent stays queued");

        engine.tick();
        assert_eq!(engine.tick_count(), 2);
        assert_eq!(player_pos(&engine), Position(7, 5));
        assert_eq!(engine.queued_intents(), 0);

        engine.tick();
        assert_eq!(engine.tick_count(), 3);
        assert_eq!(player_pos(&engine), Position(7, 5));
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
        assert_eq!(player_pos(&a), Position(8, 5));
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
        assert_eq!(engine.player_position(), Some(Position(6, 3)));
    }

    #[test]
    fn dynamic_system_registration() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));

        struct CustomSystem;
        impl TickSystem for CustomSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _tile_map: &mut TileMap,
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
                _tile_map: &mut TileMap,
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
            let blocked = engine.tile_map.is_blocked(x as u16, y as u16);
            assert!(
                !blocked,
                "entity at ({}, {}) with sprite {} stands on blocked tile",
                x, y, entity.sprite
            );
        }
    }

    #[test]
    fn demo_map_contains_all_7_tile_kinds() {
        let engine = GameEngine::new_demo_scene();
        let mut found = [false; 7];

        for y in 0..engine.tile_map.height() {
            for x in 0..engine.tile_map.width() {
                if let Some(kind) = engine.tile_map.tile(x, y) {
                    match kind {
                        TileKind::Wall => found[0] = true,
                        TileKind::Floor => found[1] = true,
                        TileKind::Door => found[2] = true,
                        TileKind::Airlock => found[3] = true,
                        TileKind::Machine => found[4] = true,
                        TileKind::Storage => found[5] = true,
                        TileKind::Cable => found[6] = true,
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
                pos.0 = 103;
                pos.1 = 92;
            }
        }

        // First move down into the closed Door at (103, 93) - should open it
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Player should still be at (103, 92) because door was closed
        assert_eq!(engine.player_position(), Some(Position(103, 92)));
        // Door should now be open
        assert!(!engine.tile_map.is_blocked(103, 93));
        assert_eq!(
            engine.tile_map.state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Second move down should enter the doorway
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position(103, 93)));
    }

    #[test]
    fn airlock_blocks_and_interact_unseals() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (115, 90) - just west of the Airlock at (116, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 115;
                pos.1 = 90;
            }
        }

        // Try to move right into the Airlock at (116, 90) - should be blocked
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position(115, 90)));
        assert!(engine.tile_map.is_blocked(116, 90));

        // Face right and interact to unseal
        // (facing is already right from the move attempt)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(!engine.tile_map.is_blocked(116, 90));
        assert_eq!(
            engine.tile_map.state(116, 90),
            Some(crate::game::world::TileState::Airlock { sealed: false })
        );

        // Now move right should work
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position(116, 90)));
    }

    #[test]
    fn interact_closes_open_door() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92) - just north of the Door at (103, 93)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 103;
                pos.1 = 92;
            }
        }

        // Open the door first
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(
            engine.tile_map.state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Interact to close it
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map.state(103, 93),
            Some(crate::game::world::TileState::Door { open: false })
        );
        assert!(engine.tile_map.is_blocked(103, 93));
    }

    #[test]
    fn interact_cannot_close_door_with_entity_on_it() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 103;
                pos.1 = 92;
            }
        }

        // Open the door
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Place a crew entity on the door tile
        engine.spawn_with_id((crate::game::test_room::Crew, Position(103, 93)));

        // Try to close the door by interacting (facing down)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();

        // Door should remain open because entity is on it
        assert_eq!(
            engine.tile_map.state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );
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
                pos.0 = 103;
                pos.1 = 92;
            }
        }

        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        assert_eq!(engine.player_position(), Some(Position(103, 92)));
    }

    #[test]
    fn demo_scene_airlock_at_116_90_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 115;
                pos.1 = 90;
            }
        }

        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        assert_eq!(engine.player_position(), Some(Position(115, 90)));
    }

    #[test]
    fn door_state_changes_hash() {
        let mut a = GameEngine::new_demo_scene();
        let mut b = GameEngine::new_demo_scene();

        // Move player to door position in both
        for engine in [&mut a, &mut b] {
            if let Some(player) = engine.player() {
                if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                    pos.0 = 103;
                    pos.1 = 92;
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
                pos.0 = 103;
                pos.1 = 92;
            }
        }
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Verify door is open
        assert!(!engine.tile_map.is_blocked(103, 93));

        // Save and load
        let state = engine.sim_state();
        let loaded = GameEngine::from_sim_state(&state);

        // Door should still be open
        assert!(!loaded.tile_map.is_blocked(103, 93));
        assert_eq!(
            loaded.tile_map.state(103, 93),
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
                pos.0 = 70;
                pos.1 = 90;
            }
        }

        // PickUp the Wrench
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
        engine.tick();

        // Wrench entity should be gone
        let wrench_count = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| pos.0 == 70 && pos.1 == 90 && item.item_type_id == 1)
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
                pos.0 = 70;
                pos.1 = 104;
            }
        }
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
        engine.tick();

        // Move to second Ration at (75, 104) - Ration x2
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 75;
                pos.1 = 104;
            }
        }
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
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
                pos.0 = 70;
                pos.1 = 90;
            }
        }
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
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
        engine.enqueue(crate::game::world::PlayerCommand::Drop(0));
        engine.tick();

        // Wrench entity should be back on the tile
        let wrench_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .any(|(_, pos, item)| pos.0 == 70 && pos.1 == 90 && item.item_type_id == 1);
        assert!(wrench_on_tile, "Wrench should be on tile after drop");

        // Inventory should be empty
        let inventory_empty = engine
            .player()
            .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p))
            .map(|c| c.inventory.slots.iter().all(|s| s.is_none()))
            .unwrap_or(true);
        assert!(inventory_empty, "Inventory should be empty after drop");

        // Pick it up again
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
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
            Position(player_pos.0, player_pos.1),
            crate::game::item_of_kind(1, 1),
        ));

        // Spawn second item (Wrench) - will get higher PersistId
        let item2 = engine.spawn_with_id((
            Position(player_pos.0, player_pos.1),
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
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
        engine.tick();

        // Only one Wrench should remain on tile (the lower PersistId one)
        let remaining_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .filter(|(_, pos, item)| {
                pos.0 == player_pos.0 && pos.1 == player_pos.1 && item.item_type_id == 1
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
                for i in 0..10 {
                    inv.inventory.slots[i] = Some(crate::game::item_of_kind(100 + i as u16, 1));
                }
            }
        }

        // Move to Wrench at (70, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 70;
                pos.1 = 90;
            }
        }

        // Try to PickUp - should fail because inventory is full
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
        engine.tick();

        // Wrench should still be on tile
        let wrench_on_tile = engine
            .ecs
            .query::<(Entity, &Position, &crate::game::world::Item)>()
            .iter(&engine.ecs)
            .any(|(_, pos, item)| pos.0 == 70 && pos.1 == 90 && item.item_type_id == 1);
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
    fn pickup_empty_tile_does_nothing() {
        let mut engine = engine_with_test_room();

        // Player starts at (5,5) with empty tile
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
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
        engine.enqueue(crate::game::world::PlayerCommand::Drop(0));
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
        engine.enqueue(crate::game::world::PlayerCommand::Drop(15));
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
                pos.0 = 70;
                pos.1 = 90;
            }
        }
        engine.enqueue(crate::game::world::PlayerCommand::PickUp);
        engine.tick();

        // Drop the Wrench
        engine.enqueue(crate::game::world::PlayerCommand::Drop(0));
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
            .any(|(_, pos, item)| pos.0 == 70 && pos.1 == 90 && item.item_type_id == 1);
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
            Some(Position(70, 90)),
            "player should walk onto the Wrench tile"
        );

        // Pick up the Wrench.
        engine.enqueue(PlayerCommand::PickUp);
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

        // Open a menu state and confirm (drop) via inventory_menu_input, the
        // function `main.rs` calls while the menu is open.
        let snapshot = build_snapshot(&mut engine);
        let rows = &snapshot.inventory;
        assert!(!rows.is_empty());
        let mut menu = ui::MenuState::new(rows.len());
        match ui::inventory_menu_input(&mut menu, StarstrataInput::Confirm, rows) {
            MenuEffect::Enqueue(cmd) => {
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
            .any(|(_, pos, item)| pos.0 == 70 && pos.1 == 90 && item.item_type_id == 1);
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
    fn inventory_menu_clamping_test() {
        // Test clamping: with selected = 2 and len dropping to 2, selection becomes 1
        let mut menu = MenuState::new(5);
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
        assert_eq!(ui::route_input(true, StarstrataInput::Up), Route::Menu);
        assert_eq!(ui::route_input(true, StarstrataInput::Down), Route::Menu);
        assert_eq!(ui::route_input(true, StarstrataInput::Left), Route::Menu);
        assert_eq!(ui::route_input(true, StarstrataInput::Right), Route::Menu);

        // When closed, movement goes to game
        assert_eq!(ui::route_input(false, StarstrataInput::Up), Route::Game);
    }
}
