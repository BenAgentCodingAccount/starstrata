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
use super::world::{Position, TileKind, TileMap};

/// Build the demo station layout into the given `TileMap`.
///
/// Creates a space station section in the middle of the 180x180 demo map
/// using all 7 `TileKind`s. Coordinates are inclusive.
///
/// Layout (x 64..=116, y 72..=108):
/// - Hull: Wall along the outline
/// - Corridor: Floor at y 88..=92, x 65..=115
/// - Divider walls: Wall at y=87 and y=93 for x 65..=115; Wall at x=90 for y 73..=86 and y 94..=107
/// - Crew quarters (NW): doorway (Floor) at (77, 87)
/// - Engineering (NE): doorway (Floor) at (103, 87); Machine tiles at (95, 76), (103, 76), (111, 76);
///   Cable tiles along y=77 from x=95 to 111
/// - Storage (SW): doorway (Floor) at (77, 93); Storage tiles along y=100 from x=68 to 86
/// - Sealed room (SE): Door at (103, 93)
/// - Airlock: Airlock tile at (116, 90)
pub fn build_demo_station(tile_map: &mut TileMap) {
    // Fill the entire demo room with Floor first
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            let _ = tile_map.set_tile(x, y, TileKind::Floor);
        }
    }

    // Hull: Wall along the outline of x 64..=116, y 72..=108
    for x in 64..=116 {
        let _ = tile_map.set_tile(x, 72, TileKind::Wall);
        let _ = tile_map.set_tile(x, 108, TileKind::Wall);
    }
    for y in 72..=108 {
        let _ = tile_map.set_tile(64, y, TileKind::Wall);
        let _ = tile_map.set_tile(116, y, TileKind::Wall);
    }

    // Corridor: Floor at y 88..=92, x 65..=115 (already Floor from fill, but explicit for clarity)
    for x in 65..=115 {
        for y in 88..=92 {
            let _ = tile_map.set_tile(x, y, TileKind::Floor);
        }
    }

    // Divider walls: Wall along y = 87 and y = 93, for x 65..=115
    for x in 65..=115 {
        let _ = tile_map.set_tile(x, 87, TileKind::Wall);
        let _ = tile_map.set_tile(x, 93, TileKind::Wall);
    }
    // Also Wall along x = 90, for y 73..=86 and for y 94..=107
    for y in 73..=86 {
        let _ = tile_map.set_tile(90, y, TileKind::Wall);
    }
    for y in 94..=107 {
        let _ = tile_map.set_tile(90, y, TileKind::Wall);
    }

    // Crew quarters (north-west): doorway (Floor) at (77, 87)
    let _ = tile_map.set_tile(77, 87, TileKind::Floor);

    // Engineering (north-east): doorway (Floor) at (103, 87)
    let _ = tile_map.set_tile(103, 87, TileKind::Floor);
    // Machine tiles at (95, 76), (103, 76), (111, 76)
    let _ = tile_map.set_tile(95, 76, TileKind::Machine);
    let _ = tile_map.set_tile(103, 76, TileKind::Machine);
    let _ = tile_map.set_tile(111, 76, TileKind::Machine);
    // Cable tiles along y = 77 from x 95 to 111 connecting them
    for x in 95..=111 {
        let _ = tile_map.set_tile(x, 77, TileKind::Cable);
    }

    // Storage (south-west): doorway (Floor) at (77, 93)
    let _ = tile_map.set_tile(77, 93, TileKind::Floor);
    // Storage tiles along y = 100 from x 68 to 86
    for x in 68..=86 {
        let _ = tile_map.set_tile(x, 100, TileKind::Storage);
    }

    // Sealed room (south-east): its only entrance is a Door tile at (103, 93)
    let _ = tile_map.set_tile(103, 93, TileKind::Door);

    // Airlock: an Airlock tile at (116, 90), the east end of the corridor, set into the hull
    let _ = tile_map.set_tile(116, 90, TileKind::Airlock);
}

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

    // Player at the center of the corridor (90, 90) - unchanged from issue
    let player_pos = Position(width / 2, height / 2);
    let player = world.spawn((player_pos, Player)).id();
    entities.push(player);

    // Crew: 2 in quarters at (70, 78) and (84, 82); 2 in engineering at (99, 80) and (107, 80)
    let crew_positions = [(70, 78), (84, 82), (99, 80), (107, 80)];
    for (x, y) in crew_positions {
        let entity = world.spawn((Position(x, y), Crew)).id();
        entities.push(entity);
    }

    // Items: 4 in storage at (70, 104), (75, 104), (80, 104), (85, 104);
    // 2 in the corridor at (70, 90) and (110, 90)
    let item_positions = [
        (70, 104),
        (75, 104),
        (80, 104),
        (85, 104),
        (70, 90),
        (110, 90),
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
