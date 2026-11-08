//! Demo scene: showcases the 2D graphics engine with varied tiles and entities.
//!
//! Spawns the player at center plus decorative entities at interesting
//! positions to demonstrate sprite rendering, camera pan/zoom, and tile culling.
//!
//! Intended for `cargo run --features graphics -- --new-game`. The Phase 1
//! test room (`test_room.rs`) is unchanged and still used by tests and `--save`.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::test_room::Player;
use super::world::{Position, TileMap};

/// Handle to the demo scene's spawned entities.
pub struct DemoScene {
    /// The player entity, suitable for `engine.set_player()`.
    pub player: Entity,
    /// All spawned entities (including the player).
    pub entities: Vec<Entity>,
}

/// Build the demo scene inside an existing `World`.
///
/// Only spawns entities; tile map setup is handled by `GameEngine::new_demo_scene`.
/// Entities are placed at visually interesting positions so the 2D renderer's
/// sprite drawing, camera pan/zoom, and view-rect culling can all be observed.
pub fn setup_demo_scene(world: &mut World) -> DemoScene {
    let width = TileMap::DEMO_ROOM_WIDTH;
    let height = TileMap::DEMO_ROOM_HEIGHT;

    let mut entities = Vec::new();

    // Player at the center of the room.
    let player_pos = Position(width / 2, height / 2);
    let player = world.spawn((player_pos, Player)).id();
    entities.push(player);

    // Decorative entities at interesting positions around the room.
    // These use the same `Player` component + `PLAYER_SPRITE` sprite ID so they
    // render with the player sprite; distinct entities at distinct positions
    // make culling and camera movement easy to observe.
    let deco_positions = [
        (2, 2),
        (width - 3, 2),
        (2, height - 3),
        (width - 3, height - 3),
        (width / 2, 2),
        (width / 2, height - 3),
        (width / 4, height / 2),
        (width * 3 / 4, height / 2),
    ];
    for (x, y) in deco_positions {
        let entity = world.spawn((Position(x, y), Player)).id();
        entities.push(entity);
    }

    DemoScene { player, entities }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::world::TileMap;

    #[test]
    fn demo_scene_spawns_player_at_center() {
        let mut world = World::new();
        let demo = setup_demo_scene(&mut world);
        let pos = world.get::<Position>(demo.player).expect("player position");
        assert_eq!(*pos, Position(10, 10)); // DEMO_ROOM_WIDTH/2 = 10
        assert!(world.get::<Player>(demo.player).is_some());
    }

    #[test]
    fn demo_scene_spawns_entities() {
        let mut world = World::new();
        let demo = setup_demo_scene(&mut world);
        // Player + 8 decorative entities = 9 total
        assert_eq!(demo.entities.len(), 9);
        for entity in &demo.entities {
            assert!(world.get::<Player>(*entity).is_some());
        }
    }
}
