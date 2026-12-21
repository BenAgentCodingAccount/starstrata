//! Phase 1 test scenario: an enclosed 10x10 room with a player at the center.
//!
//! Border ring is `Wall`; interior is `Floor`. Room dimensions are pinned by
//! [`TileMap::TEST_ROOM_WIDTH`] / [`TileMap::TEST_ROOM_HEIGHT`].

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::world::{Position, TileMap};
use crate::game::defs::Who;
use crate::game::spawn_with_id;

/// Marks the player entity. `GameEngine::set_player` keeps it on the
/// possessed person (`PossessedActor`) and no other entity.
#[derive(bevy_ecs::component::Component)]
pub struct Player;

/// Marker for crew entities (non-player characters).
#[derive(bevy_ecs::component::Component)]
pub struct Crew;

/// Populate `world` with the Phase 1 test room and return the player entity.
///
/// Walls on the border (x or y at 0 or max), floor inside; player spawned at
/// `Position::primary(5, 5)` with a [`Player`] marker, dressed in the
/// player's outfit (`outfits.ron`) when `world` has the `Defs`.
/// The authoritative [`TileMap`] lives on `GameEngine` (built from the same
/// constants), so the world only carries entities here.
pub fn setup_test_room(world: &mut World) -> Entity {
    let width = TileMap::TEST_ROOM_WIDTH;
    let height = TileMap::TEST_ROOM_HEIGHT;
    let player_pos = Position::primary(width / 2, height / 2);
    debug_assert_eq!(player_pos, Position::primary(5, 5));

    let player = spawn_with_id(world, (player_pos, Player));
    crate::game::equipment::outfit::dress(world, player, Who::Player, None);
    crate::game::skills::give(world, player, Who::Player, None);
    player
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::engine::NextPersistId;

    #[test]
    fn room_has_player_at_center() {
        let mut world = World::new();
        world.insert_resource(NextPersistId(1));
        let player = setup_test_room(&mut world);
        let pos = world.get::<Position>(player).expect("position");
        assert_eq!(*pos, Position::primary(5, 5));
        assert!(world.get::<Player>(player).is_some());
    }
}
