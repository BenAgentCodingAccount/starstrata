//! Core simulation engine: discrete ticks, buffered input, deterministic
//! single-threaded execution (AGENTS.md Rule #1, #2).
//!
//! Fixed system order per tick: dequeue exactly one `MoveIntent` -> resolve
//! movement against the tile map -> bump callback. No delta time, no
//! rendering, no parallelism.

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::test_room::setup_test_room;
use super::world::{MoveIntent, Position, TileKind, TileMap};

/// A trait for tick systems to implement, allowing registration in a fixed order.
/// Systems receive mutable access to the ECS world and the tile map, and the
/// current tick count for deterministic behavior.
pub trait TickSystem: Send + Sync {
    fn run(&mut self, _world: &mut World, _tile_map: &TileMap, _tick: u64);
}

/// No-op physics system (placeholder for Phase 2+).
pub struct PhysicsSystem;
impl TickSystem for PhysicsSystem {
    fn run(&mut self, _world: &mut World, _tile_map: &TileMap, _tick: u64) {}
}

/// No-op entity system (placeholder for Phase 2+).
pub struct EntitySystem;
impl TickSystem for EntitySystem {
    fn run(&mut self, _world: &mut World, _tile_map: &TileMap, _tick: u64) {}
}

/// No-op world system (placeholder for Phase 2+).
pub struct WorldSystem;
impl TickSystem for WorldSystem {
    fn run(&mut self, _world: &mut World, _tile_map: &TileMap, _tick: u64) {}
}

/// Movement system: single, well-defined transformation (AGENTS.md Rule
/// #3). Target must be in bounds and not a `Wall`; otherwise the intent
/// is silently dropped.
pub struct MovementSystem;
impl TickSystem for MovementSystem {
    fn run(&mut self, _world: &mut World, _tile_map: &TileMap, _tick: u64) {
        // This system doesn't directly use tick, but the signature is uniform.
        // The actual movement logic is in GameEngine::tick where we have access
        // to the input buffer and player entity.
    }
}

/// Fixed-order system schedule. Systems are executed in the order they are
/// registered, which must be: input → movement → physics → entity → world.
/// For Phase 1, only movement does work; the rest are no-ops.
pub struct SystemSchedule {
    systems: Vec<Box<dyn TickSystem>>,
}

impl SystemSchedule {
    /// Create a new schedule with the Phase 1 fixed system order.
    pub fn phase1() -> Self {
        Self {
            systems: vec![
                Box::new(MovementSystem),
                Box::new(PhysicsSystem),
                Box::new(EntitySystem),
                Box::new(WorldSystem),
            ],
        }
    }

    /// Execute all systems in order. This is called once per tick.
    pub fn run_all(&mut self, world: &mut World, tile_map: &TileMap, tick: u64) {
        for system in &mut self.systems {
            system.run(world, tile_map, tick);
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

impl GameEngine {
    pub fn new(tile_map: TileMap) -> Self {
        Self {
            tile_map,
            ecs: World::new(),
            input_buffer: VecDeque::new(),
            player: None,
            tick_count: 0,
            schedule: SystemSchedule::phase1(),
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

    /// Returns a reference to the tile map for rendering.
    pub fn tile_map(&self) -> &TileMap {
        &self.tile_map
    }

    /// Designate the entity that movement intents move.
    pub fn set_player(&mut self, entity: Entity) {
        self.player = Some(entity);
    }

    pub fn player(&self) -> Option<Entity> {
        self.player
    }

    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Player position snapshot for read-only consumption by renderers.
    pub fn player_position(&self) -> Option<Position> {
        self.player
            .and_then(|e| self.ecs.get::<Position>(e))
            .copied()
    }

    /// Queue an intent. Nothing is applied until the next `tick`, which takes
    /// exactly one queued intent. Unconsumed intents remain queued across
    /// ticks (never lost).
    pub fn enqueue_move(&mut self, intent: MoveIntent) {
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
        // Fixed system order: input -> movement -> physics -> entity -> world
        // Input phase: dequeue exactly one MoveIntent
        let intent = self.input_buffer.pop_front();

        // Movement phase: resolve the intent if present
        if let Some(intent) = intent {
            if let Some(player) = self.player {
                Self::movement_system(&mut self.ecs, &self.tile_map, player, intent);
            }
        }

        // Physics phase (no-op in Phase 1)
        // Entity phase (no-op in Phase 1)
        // World phase (no-op in Phase 1)
        // Run all systems via schedule (movement is no-op here since we did it above,
        // but this maintains the contract for when physics/entity/world do work)
        self.schedule
            .run_all(&mut self.ecs, &self.tile_map, self.tick_count);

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

    /// Movement system: single, well-defined transformation (AGENTS.md Rule
    /// #3). Target must be in bounds and not a `Wall`; otherwise the intent
    /// is silently dropped.
    fn movement_system(world: &mut World, tile_map: &TileMap, player: Entity, intent: MoveIntent) {
        let Some(pos) = world.get::<Position>(player) else {
            return; // Player has no position: nothing to move.
        };
        let (x, y) = (pos.0, pos.1);
        let target = (
            i32::from(x) + i32::from(intent.dx),
            i32::from(y) + i32::from(intent.dy),
        );
        let (tx, ty) = (u16::try_from(target.0).ok(), u16::try_from(target.1).ok());
        let valid = match (tx, ty) {
            (Some(tx), Some(ty)) => !tile_map.is_blocked(tx, ty),
            _ => false,
        };
        if valid {
            if let Some(mut pos) = world.get_mut::<Position>(player) {
                pos.0 = tx.unwrap();
                pos.1 = ty.unwrap();
            }
        }
        // Blocked: drop the intent, position unchanged.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_room::setup_test_room;
    use crate::game::world::TileKind;

    fn engine_with_test_room() -> GameEngine {
        let mut tile_map = TileMap::filled(
            TileMap::TEST_ROOM_WIDTH,
            TileMap::TEST_ROOM_HEIGHT,
            TileKind::Floor,
        );
        // Add border walls: x=0, x=width-1, y=0, y=height-1
        for x in 0..TileMap::TEST_ROOM_WIDTH {
            tile_map.set_tile(x, 0, TileKind::Wall);
            tile_map.set_tile(x, TileMap::TEST_ROOM_HEIGHT - 1, TileKind::Wall);
        }
        for y in 0..TileMap::TEST_ROOM_HEIGHT {
            tile_map.set_tile(0, y, TileKind::Wall);
            tile_map.set_tile(TileMap::TEST_ROOM_WIDTH - 1, y, TileKind::Wall);
        }
        let mut engine = GameEngine::new(tile_map);
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);
        engine
    }

    fn player_pos(engine: &GameEngine) -> Position {
        engine.player_position().expect("player position")
    }

    #[test]
    fn player_moves_right_when_floor_ahead() {
        let mut engine = engine_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(player_pos(&engine), Position(6, 5));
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
        assert_eq!(player_pos(&engine), Position(1, 5));
        // Next left would target x=0 (Wall) -> dropped, position unchanged.
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
        assert_eq!(player_pos(&engine), Position(1, 5));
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
        assert_eq!(player_pos(&engine), Position(1, 5));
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
        // 25 up / 25 down: oscillates y=5<->4 (walls at y=0 and y=9 never reached).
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
}
