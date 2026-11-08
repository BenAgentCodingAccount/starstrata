//! Demo scene: showcases the 2D graphics engine with varied tiles and entities.
//!
//! Spawns the player at center plus decorative entities at interesting
//! positions to demonstrate sprite rendering, camera pan/zoom, and tile culling.
//!
//! Intended for `cargo run --features graphics -- --new-game`. The Phase 1
//! test room (`test_room.rs`) is unchanged and still used by tests and `--save`.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::test_room::{Crew, Item, Player};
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

    // Crew at player-relative offsets (-4,-3), (4,-3), (-4,3), (4,3)
    // from player center (90,90) -> (86,87), (94,87), (86,93), (94,93)
    let crew_positions = [
        (width / 2 - 4, height / 2 - 3),
        (width / 2 + 4, height / 2 - 3),
        (width / 2 - 4, height / 2 + 3),
        (width / 2 + 4, height / 2 + 3),
    ];
    for (x, y) in crew_positions {
        let entity = world.spawn((Position(x, y), Crew)).id();
        entities.push(entity);
    }

    // 6 loose items at player-relative offsets
    let item_positions = [
        (width / 2 - 2, height / 2), // (-2, 0)
        (width / 2 + 2, height / 2), // (2, 0)
        (width / 2, height / 2 - 2), // (0, -2)
        (width / 2, height / 2 + 2), // (0, 2)
        (width / 2 - 6, height / 2), // (-6, 0)
        (width / 2 + 6, height / 2), // (6, 0)
    ];
    for (x, y) in item_positions {
        let entity = world.spawn((Position(x, y), Item::new(1, 1, 10))).id();
        entities.push(entity);
    }

    DemoScene { player, entities }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_scene_spawns_player_at_center() {
        let mut world = World::new();
        let demo = setup_demo_scene(&mut world);
        let pos = world.get::<Position>(demo.player).expect("player position");
        assert_eq!(*pos, Position(90, 90)); // DEMO_ROOM_WIDTH/2 = 90
        assert!(world.get::<Player>(demo.player).is_some());
    }

    #[test]
    fn demo_scene_spawns_entities() {
        let mut world = World::new();
        let demo = setup_demo_scene(&mut world);
        // 1 Player + 4 Crew + 6 Items = 11 total
        assert_eq!(demo.entities.len(), 11);

        // Verify exactly one Player
        let player_count = demo
            .entities
            .iter()
            .filter(|e| world.get::<Player>(**e).is_some())
            .count();
        assert_eq!(player_count, 1);

        // Verify 4 Crew
        let crew_count = demo
            .entities
            .iter()
            .filter(|e| world.get::<Crew>(**e).is_some())
            .count();
        assert_eq!(crew_count, 4);

        // Verify 6 Items
        let item_count = demo
            .entities
            .iter()
            .filter(|e| world.get::<Item>(**e).is_some())
            .count();
        assert_eq!(item_count, 6);
    }
}
