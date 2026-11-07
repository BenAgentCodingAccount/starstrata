//! Game engine core: deterministic tick-based simulation with bevy_ecs.
//!
//! Pure simulation layer — no rendering, no input libraries, no delta time.
//! See AGENTS.md Rule #1 and #2.

pub mod demo_scene;
pub mod engine;
pub mod test_room;
pub mod world;

// Re-export core types for convenient imports.
pub use engine::{GameEngine, FLOOR_SPRITE, PLAYER_SPRITE, WALL_SPRITE};
pub use demo_scene::{DemoScene, setup_demo_scene};
pub use test_room::{setup_test_room, Player};
pub use world::{MoveIntent, Position, TileKind, TileMap};
