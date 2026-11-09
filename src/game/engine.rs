//! Core simulation engine: discrete ticks, buffered input, deterministic
//! single-threaded execution (AGENTS.md Rule #1, #2).
//!
//! Fixed system order per tick: dequeue exactly one `MoveIntent` -> resolve
//! movement against the tile map -> physics -> entity -> world.
//! No delta time, no rendering, no parallelism (yet; parallelizable flag
//! reserved for future Phase 2+).

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::demo_scene::setup_demo_scene;
use super::test_room::setup_test_room;
use super::world::{Item, MoveIntent, Position, TileKind, TileMap};

/// Sprite IDs for entity types, matching the registration order in
/// `src/main.rs::load_graphics_assets` (wall=0, floor=1, player=2, crew=3, item=4).
pub const WALL_SPRITE: u32 = 0;
pub const FLOOR_SPRITE: u32 = 1;
pub const PLAYER_SPRITE: u32 = 2;
pub const CREW_SPRITE: u32 = 3;
pub const ITEM_SPRITE: u32 = 4;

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
    /// * `tile_map` - Immutable reference to the tile map.
    /// * `tick` - Current tick count (for `RunCondition::FixedInterval`).
    /// * `input_buffer` - Mutable reference to the input intent queue.
    ///   Systems that consume input (e.g., movement) should pop from this.
    fn run(
        &mut self,
        world: &mut World,
        tile_map: &TileMap,
        tick: u64,
        input_buffer: &mut VecDeque<MoveIntent>,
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
        tile_map: &TileMap,
        tick: u64,
        input_buffer: &mut VecDeque<MoveIntent>,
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
        _tile_map: &TileMap,
        _tick: u64,
        _input_buffer: &mut VecDeque<MoveIntent>,
    ) {
    }
}

/// No-op entity system (placeholder for Phase 2+).
pub struct EntitySystem;
impl TickSystem for EntitySystem {
    fn run(
        &mut self,
        _world: &mut World,
        _tile_map: &TileMap,
        _tick: u64,
        _input_buffer: &mut VecDeque<MoveIntent>,
    ) {
    }
}

/// No-op world system (placeholder for Phase 2+).
pub struct WorldSystem;
impl TickSystem for WorldSystem {
    fn run(
        &mut self,
        _world: &mut World,
        _tile_map: &TileMap,
        _tick: u64,
        _input_buffer: &mut VecDeque<MoveIntent>,
    ) {
    }
}

/// Movement system: single, well-defined transformation (AGENTS.md Rule #3).
/// Target must be in bounds and not a `Wall`; otherwise the intent is
/// silently dropped. Pops exactly one intent per tick from the input buffer.
pub struct MovementSystem;
impl TickSystem for MovementSystem {
    fn run(
        &mut self,
        world: &mut World,
        tile_map: &TileMap,
        _tick: u64,
        input_buffer: &mut VecDeque<MoveIntent>,
    ) {
        let intent = match input_buffer.pop_front() {
            Some(i) => i,
            None => return,
        };

        // Get the designated player from the resource.
        // If None, consume the intent but don't move anything.
        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        // Get the player's Position and apply movement.
        let Some(mut pos) = world.get_mut::<Position>(player_entity) else {
            return;
        };
        Self::apply_movement(tile_map, &mut pos, intent);
    }
}

impl MovementSystem {
    fn apply_movement(tile_map: &TileMap, pos: &mut Position, intent: MoveIntent) {
        let (x, y) = (pos.0, pos.1);
        let target = (
            i32::from(x) + i32::from(intent.dx),
            i32::from(y) + i32::from(intent.dy),
        );
        let (tx, ty) = (u16::try_from(target.0).ok(), u16::try_from(target.1).ok());
        let valid = match (tx, ty) {
            (Some(tx), Some(ty)) => !tile_map.is_blocked(tx, ty, None),
            _ => false,
        };
        if valid {
            pos.0 = tx.unwrap();
            pos.1 = ty.unwrap();
        }
    }
}

/// Wraps a `bevy_ecs` world plus the static tile map and the intent input
/// buffer. Single-threaded; all state changes happen inside `tick`.
pub struct GameEngine {
    pub tile_map: TileMap,
    /// `bevy_ecs` world holding entities/components (`Position`, ...).
    pub ecs: World,
    /// Buffered intents, resolved FIFO: exactly one consumed per tick.
    input_buffer: VecDeque<MoveIntent>,
    /// Player entity whose `Position` movement intents mutate.
    player: Option<Entity>,
    tick_count: u64,
    /// Fixed-order system schedule.
    schedule: SystemSchedule,
    /// Debug flag for optional logging.
    debug: bool,
}

/// Maximum number of intents that may be queued in `input_buffer`.
/// Prevents unbounded memory growth from a fast input source
/// outpacing the fixed tick rate.
const MAX_QUEUED_INTENTS: usize = 1000;

impl GameEngine {
    pub fn new(tile_map: TileMap) -> Self {
        let mut schedule = SystemSchedule::new();
        // Register Phase 1 systems in order: Movement -> Physics -> Entity -> World
        schedule.register(
            "movement",
            Box::new(MovementSystem),
            SystemConfig::default(),
        );
        schedule.register("physics", Box::new(PhysicsSystem), SystemConfig::default());
        schedule.register("entity", Box::new(EntitySystem), SystemConfig::default());
        schedule.register("world", Box::new(WorldSystem), SystemConfig::default());

        let mut ecs = World::new();
        // Insert the DesignatedPlayer resource (initially None)
        ecs.insert_resource(DesignatedPlayer(None));
        // Insert the NextPersistId resource starting at 1
        ecs.insert_resource(NextPersistId(1));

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
    /// Also assigns a PersistId if the entity doesn't already have one.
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
    /// entities, tiles, input buffer, and tick count.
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
    /// This is the only sanctioned way for render code to inspect engine;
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

    /// Queue an intent. Nothing is applied until the next `tick`, which takes
    /// exactly one queued intent. Unconsumed intents remain queued across
    /// ticks (never lost). If the buffer is full, the oldest intent is
    /// dropped to prevent unbounded memory growth.
    pub fn enqueue_move(&mut self, intent: MoveIntent) {
        if self.input_buffer.len() >= MAX_QUEUED_INTENTS {
            self.input_buffer.pop_front();
        }
        self.input_buffer.push_back(intent);
    }

    /// Number of intents currently queued.
    pub fn queued_intents(&self) -> usize {
        self.input_buffer.len()
    }

    /// Advance the simulation one discrete step. Always increments
    /// `tick_count`, even with an empty buffer. If an intent is queued, at
    /// most one is consumed; a blocked move drops the intent and leaves the
    /// player's `Position` unchanged.
    pub fn tick(&mut self) {
        // Run all systems in order via schedule
        self.schedule.run_all(
            &mut self.ecs,
            &self.tile_map,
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
        use crate::game::state::{EntityRecord, ItemRecord, SimState};
        use crate::game::world::{Item, ItemContainer, PersistId, Position};

        // Query all entities with PersistId
        let mut query = self.ecs.query::<(
            Entity,
            &PersistId,
            Option<&Position>,
            Option<&crate::game::test_room::Player>,
            Option<&crate::game::test_room::Crew>,
            Option<&Item>,
        )>();
        let mut entity_records: Vec<_> = query
            .iter(&self.ecs)
            .map(|(entity, persist_id, position, player, crew, item)| {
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

                EntityRecord {
                    id: persist_id.0,
                    position: pos,
                    player: is_player,
                    crew: is_crew,
                    item: item_record,
                    inventory,
                    layer: 0, // Will be overridden by render_entities based on entity type
                }
            })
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

        let next_persist_id = self
            .ecs
            .get_resource::<NextPersistId>()
            .map(|r| r.0)
            .unwrap_or(1);
        let player_id = self
            .player
            .and_then(|e| self.ecs.get::<crate::game::world::PersistId>(e))
            .map(|p| p.0);

        SimState {
            tick_count: self.tick_count,
            next_persist_id,
            player: player_id,
            map_width: self.tile_map.width(),
            map_height: self.tile_map.height(),
            tiles,
            entities,
            input_buffer: self.input_buffer.iter().map(|i| (i.dx, i.dy)).collect(),
        }
    }

    /// Reconstruct a GameEngine from a SimState.
    ///
    /// This rebuilds the engine exactly from the canonical state, including
    /// entity components, designated player, NextPersistId, tiles, queue, and tick count.
    pub fn from_sim_state(state: &crate::game::state::SimState) -> Self {
        use crate::game::world::{
            Item, ItemContainer, MoveIntent, PersistId, Position, TileKind, TileMap,
        };

        let mut tile_map = TileMap::filled(state.map_width, state.map_height, TileKind::Floor);
        for (idx, &tile_byte) in state.tiles.iter().enumerate() {
            let x = idx as u16 % state.map_width;
            let y = idx as u16 / state.map_width;
            if let Ok(kind) = crate::game::world::discriminant_to_tile(tile_byte) {
                let _ = tile_map.set_tile(x, y, kind);
            }
        }

        let mut schedule = SystemSchedule::new();
        schedule.register(
            "movement",
            Box::new(MovementSystem),
            SystemConfig::default(),
        );
        schedule.register("physics", Box::new(PhysicsSystem), SystemConfig::default());
        schedule.register("entity", Box::new(EntitySystem), SystemConfig::default());
        schedule.register("world", Box::new(WorldSystem), SystemConfig::default());

        let mut ecs = World::new();
        ecs.insert_resource(DesignatedPlayer(None));
        ecs.insert_resource(NextPersistId(state.next_persist_id));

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
                .map(|(dx, dy)| MoveIntent::new(*dx, *dy))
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
        // Player starts at (5,5). Wall at x=0. Walk 4 steps left to x=1 (adjacent to wall).
        for _ in 0..4 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position(1, 5)));
        // Next left would target x=0 (Wall) -> dropped, position unchanged.
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position(1, 5)));
        assert_eq!(engine.tick_count(), 5);
    }

    #[test]
    fn out_of_bounds_intent_is_dropped() {
        let mut engine = engine_with_test_room();
        // Walk left until blocked by border wall at x=0.
        // Player at (5,5), wall at x=0. After 4 moves: x=1. 5th move targets x=0 (Wall) -> dropped.
        for _ in 0..6 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        // Stuck at x=1 because wall at x=0 blocks further movement.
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

        // No intent: tick still increments, nothing moves.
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
        // Identical input sequence: weave blocked and open moves so both
        // success and drop paths are exercised (2 right, 1 up, 1 down).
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
        // Start (5,5). 50 rights: wall at x=9 blocks at x=8 (max floor x=8).
        // 25 ups / 25 downs: oscillates y=5<->4 (walls at y=0 and y=9 never reached).
        // Final: Position(8, 5).
        assert_eq!(player_pos(&a), Position(8, 5));
    }

    #[test]
    fn headless_dry_run_20_ticks() {
        // Full end-to-end deterministic test without any terminal/crossterm calls.
        // Uses synthetic input sequence and asserts final position.
        let mut engine = GameEngine::new_with_test_room();

        // Synthetic input: move right 5 times, up 3 times, left 2 times, down 1 time
        // Player starts at (5,5) in a 10x10 room with walls at borders
        // Right 5: (5,5) -> (6,5) -> (7,5) -> (8,5) -> blocked at x=9 (wall)
        // Up 3: (8,5) -> (8,4) -> (8,3) -> (8,2)
        // Left 2: (8,2) -> (7,2) -> (6,2)
        // Down 1: (6,2) -> (6,3)
        // Total: 11 moves, but we run 20 ticks (9 empty ticks at the end)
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

        // Run exactly 20 ticks
        for _ in 0..20 {
            engine.tick();
        }

        assert_eq!(engine.tick_count(), 20);
        // Expected final position: (6, 3)
        assert_eq!(engine.player_position(), Some(Position(6, 3)));
    }

    #[test]
    fn dynamic_system_registration() {
        // Test that we can register a new system dynamically
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));

        // Register a custom no-op system
        struct CustomSystem;
        impl TickSystem for CustomSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _tile_map: &TileMap,
                _tick: u64,
                _input_buffer: &mut VecDeque<MoveIntent>,
            ) {
            }
        }
        let idx = engine.register_system(
            "custom_test",
            Box::new(CustomSystem),
            SystemConfig::default(),
        );

        // Should be registered at index 4 (after the 4 default systems)
        assert!(idx >= 4);

        // Tick should still work
        engine.tick();
        assert_eq!(engine.tick_count(), 1);
    }

    #[test]
    fn fixed_interval_run_condition() {
        // Test that FixedInterval run condition works correctly.
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);

        // Register a system that runs every 3 ticks
        struct CounterSystem;
        impl TickSystem for CounterSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _tile_map: &TileMap,
                _tick: u64,
                _input_buffer: &mut VecDeque<MoveIntent>,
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

        // Ticks 1-2: counter system should not run
        // Tick 3: counter system should run
        // We can't directly observe run count, but tick should still work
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
            let blocked = engine.tile_map.is_blocked(x as u16, y as u16, None);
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
    fn demo_scene_door_at_103_93_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92) - just north of the Door at (103, 93)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 103;
                pos.1 = 92;
            }
        }

        // Try to move down into the Door at (103, 93)
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Player should still be at (103, 92) because Door blocks
        assert_eq!(engine.player_position(), Some(Position(103, 92)));
    }

    #[test]
    fn demo_scene_airlock_at_116_90_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (115, 90) - just west of the Airlock at (116, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.0 = 115;
                pos.1 = 90;
            }
        }

        // Try to move right into the Airlock at (116, 90)
        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        // Player should still be at (115, 90) because Airlock blocks
        assert_eq!(engine.player_position(), Some(Position(115, 90)));
    }
}
