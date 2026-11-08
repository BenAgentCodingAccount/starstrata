//! Phase 1 test scenario: an enclosed 10x10 room with a player at the center.
//!
//! Border ring is `Wall`; interior is `Floor`. Room dimensions are pinned by
//! [`TileMap::TEST_ROOM_WIDTH`] / [`TileMap::TEST_ROOM_HEIGHT`].

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::world::{Position, TileMap};

/// Tile the player entity carries, expected to exist at exactly one entity
/// per room.
#[derive(bevy_ecs::component::Component)]
pub struct Player;

/// Marker for crew entities (non-player characters).
#[derive(bevy_ecs::component::Component)]
pub struct Crew;

/// Item data for loose items in the world.
#[derive(bevy_ecs::component::Component)]
pub struct Item {
    pub kind: u32,
    pub count: u32,
    pub value: u32,
}

impl Item {
    pub fn new(kind: u32, count: u32, value: u32) -> Self {
        Item { kind, count, value }
    }
}

/// Populate `world` with the Phase 1 test room and return the player entity.
///
/// Walls on the border (x or y at 0 or max), floor inside; player spawned at
/// `Position(5, 5)` with a [`Player`] marker. The authoritative [`TileMap`]
/// lives on `GameEngine` (built from the same constants), so the world only
/// carries entities here.
pub fn setup_test_room(world: &mut World) -> Entity {
    let width = TileMap::TEST_ROOM_WIDTH;
    let height = TileMap::TEST_ROOM_HEIGHT;
    let player_pos = Position(width / 2, height / 2);
    debug_assert_eq!(player_pos, Position(5, 5));

    world.spawn((player_pos, Player)).id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_has_player_at_center() {
        let mut world = World::new();
        let player = setup_test_room(&mut world);
        let pos = world.get::<Position>(player).expect("position");
        assert_eq!(*pos, Position(5, 5));
        assert!(world.get::<Player>(player).is_some());
    }
}
