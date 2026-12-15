//! Demo scene: showcases the 2D graphics engine with varied tiles and entities.
//!
//! Spawns the player at center plus decorative entities at interesting
//! positions to demonstrate sprite rendering, camera pan/zoom, and tile culling.
//!
//! Intended for `cargo run --features graphics -- --new-game`. The Phase 1
//! test room (`test_room.rs`) is unchanged and still used by tests and `--save`.

use super::test_room::{Crew, Player};
use crate::game::defs::Who;
use crate::game::equipment::outfit::dress;
use crate::game::grid::GridTransform;
use crate::game::routine::{CrewRole as RoutineCrewRole, Phase};
use crate::game::world::{
    CrewRole, Decoration, Fixture, FixtureKind, Heading, MoveSpeed, OpenedDoor, Path, Position,
    Routine, StepCooldown, TileKind, TileMap, Underlay,
};
use crate::game::{item_of_kind, spawn_with_id};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

/// Build the demo station layout into the given `TileMap`.
///
/// Creates a space station section in the middle of the 180x180 demo map
/// using all 10 `TileKind`s. The station sits in space: the map-wide
/// underlay is `Space`, every tile outside the hull rectangle is `Space`,
/// and every tile inside or on the hull has a subfloor flag set.
/// Coordinates are inclusive.
///
/// Layout (x 64..=116, y 72..=108):
/// - Hull: Wall along the outline
/// - Corridor: Floor at y 88..=92, x 65..=115
/// - Divider walls: Wall at y=87 and y=93 for x 65..=115; Wall at x=90 for y 73..=86 and y 94..=107
/// - Crew quarters (NW): doorway (Floor) at (77, 87)
/// - Engineering (NE): doorway (Floor) at (103, 87); Machine tiles at (95, 76), (103, 76), (111, 76);
///   Cable tiles along y=77 from x=95 to 111, plus a vertical cable at x=103 from y=78 to y=82
///   connecting the line to the reactor at (103, 83);
/// - Storage (SW): doorway (Floor) at (77, 93); Storage tiles along y=100 from x=68 to 86
/// - Sealed room (SE): Door at (103, 93)
/// - Airlock: Airlock tile at (116, 90)
///
/// Station bounds constants for external use (e.g., camera fitting).
pub const STATION_MIN_X: u16 = 64;
pub const STATION_MAX_X: u16 = 116;
pub const STATION_MIN_Y: u16 = 72;
pub const STATION_MAX_Y: u16 = 108;

pub fn build_demo_station(tile_map: &mut TileMap) {
    // The station sits in space: the map-wide underlay is Space, and every
    // tile outside the hull rectangle becomes Space. Tiles inside the hull
    // keep their floor tile kinds and each gets a subfloor flag.
    tile_map.set_underlay(Underlay::Space);
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            if !(STATION_MIN_X..=STATION_MAX_X).contains(&x)
                || !(STATION_MIN_Y..=STATION_MAX_Y).contains(&y)
            {
                let _ = tile_map.set_tile(x, y, TileKind::Space);
            }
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
    // Vertical cable from the line down to the reactor at (103, 83)
    for y in 78..=82 {
        let _ = tile_map.set_tile(103, y, TileKind::Cable);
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

    // Wall lights (`crate::game::fixtures`).
    // Engineering (north-east): 2 on the north wall (y = 72), each over a
    // cable spur run up from the line at y = 77, so they are on the
    // reactor network and powered.
    for x in [96, 107] {
        for y in 74..=76 {
            let _ = tile_map.set_tile(x, y, TileKind::Cable);
        }
        let _ = tile_map.set_fixture(
            (x, 73, Heading::N),
            Some(Fixture::new(FixtureKind::WallLight)),
        );
    }
    // Each other room: 1 on its west wall, not wired to any cable, so it
    // starts dark. Crew quarters (north-west), storage (south-west) and the
    // sealed room (south-east).
    for (x, y) in [(65, 80), (65, 96), (91, 100)] {
        let _ = tile_map.set_fixture(
            (x, y, Heading::W),
            Some(Fixture::new(FixtureKind::WallLight)),
        );
    }

    // Every tile inside or on the hull gets a subfloor flag.
    for y in STATION_MIN_Y..=STATION_MAX_Y {
        for x in STATION_MIN_X..=STATION_MAX_X {
            let _ = tile_map.set_subfloor(x, y, true);
        }
    }
}

/// Where the demo shuttle starts: docked to the station's airlock, its own
/// airlock (0, 6) on the tile just east of the station's (116, 90). Its nose
/// (local -y) points up the screen.
pub const SHUTTLE_TRANSFORM: GridTransform = GridTransform::at_tile(117, 84, 0);

/// The station's docking port (its airlock).
pub const STATION_PORT: (u16, u16) = (116, 90);

/// The shuttle's docking port (its airlock), in shuttle coordinates.
pub const SHUTTLE_PORT: (u16, u16) = (0, 6);

/// Demo shuttle size in tiles.
pub const SHUTTLE_WIDTH: u16 = 8;
/// Demo shuttle size in tiles.
pub const SHUTTLE_HEIGHT: u16 = 12;

/// The demo shuttle's reactor tile, in shuttle tile coordinates.
pub const SHUTTLE_REACTOR: (u16, u16) = (2, 7);

/// The demo shuttle's helm, at its nose, in shuttle tile coordinates. The
/// pilot stands on the tile below it, facing up.
pub const SHUTTLE_HELM: (u16, u16) = (3, 1);

/// Build the demo shuttle's tiles: a small sealed hull, nose up, with a
/// helm at the nose, an airlock on its west side (its docking port), a
/// reactor bay and two lamps on one cable run. The cable reaches the port,
/// so a cable beside the station's port would join the two power networks.
/// Coordinates are the shuttle's own.
///
/// ```text
///    01234567
///  0 ########
///  1 #..H...#
///  2 #......#
///  3 #.LC...#
///  4 #..C...#
///  5 #..C...#
///  6 ACCC...#
///  7 #.RC...#
///  8 #..C...#
///  9 #..CCL.#
/// 10 #......#
/// 11 ########
/// ```
/// `R` is where the reactor (an entity) stands; its tile is floor.
pub fn build_demo_shuttle() -> TileMap {
    let (w, h) = (SHUTTLE_WIDTH, SHUTTLE_HEIGHT);
    let mut map = TileMap::filled(w, h, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                let _ = map.set_tile(x, y, TileKind::Wall);
            }
            let _ = map.set_subfloor(x, y, true);
        }
    }
    let (px, py) = SHUTTLE_PORT;
    let _ = map.set_tile(px, py, TileKind::Airlock);
    for y in 3..=9 {
        let _ = map.set_tile(3, y, TileKind::Cable);
    }
    for x in 1..=2 {
        let _ = map.set_tile(x, 6, TileKind::Cable);
    }
    let _ = map.set_tile(4, 9, TileKind::Cable);
    let _ = map.set_tile(2, 3, TileKind::Lamp);
    let _ = map.set_tile(5, 9, TileKind::Lamp);
    let (hx, hy) = SHUTTLE_HELM;
    let _ = map.set_tile(hx, hy, TileKind::Helm);
    map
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
    let player_pos = Position::primary(width / 2, height / 2);
    let player = spawn_with_id(world, (player_pos, Player));
    dress(world, player, Who::Player, None);
    entities.push(player);

    // Crew: spawn at home bunks with roles and routines per #87.
    // Demo routines:
    //   0: Engineer, home (67,74), work (95,79), phase Work, 300 ticks
    //   1: Engineer, home (71,74), work (111,79), phase Home, 225 ticks
    //   2: Quartermaster, home (75,74), work (72,102), phase Work, 150 ticks
    //   3: Quartermaster, home (79,74), work (82,102), phase Home, 75 ticks
    let crew_defs = [
        ((67, 74), RoutineCrewRole::Engineer, Phase::Work, 300),
        ((71, 74), RoutineCrewRole::Engineer, Phase::Home, 225),
        ((75, 74), RoutineCrewRole::Quartermaster, Phase::Work, 150),
        ((79, 74), RoutineCrewRole::Quartermaster, Phase::Home, 75),
    ];
    for (def_index, (pos, role, phase, phase_ticks_left)) in crew_defs.iter().enumerate() {
        let entity = spawn_with_id(
            world,
            (
                Position::primary(pos.0, pos.1),
                Crew,
                CrewRole(*role),
                Path(vec![]),
                MoveSpeed { ticks_per_step: 3 },
                StepCooldown(0),
                OpenedDoor(Vec::new()),
                Heading::S,
                Routine {
                    def_index: def_index as u8,
                    phase: *phase,
                    phase_ticks_left: *phase_ticks_left,
                    idle_ticks_left: 0,
                    replan_ticks_left: 0,
                },
            ),
        );
        dress(world, entity, Who::Crew, Some(*role));
        entities.push(entity);
    }

    // Items per #72 (the storage room's rations and batteries start inside
    // its storage units: `storage.rs`, stocked once the units exist):
    // Corridor (70, 90): Wrench x1 (kind 1)
    // Corridor (110, 90): Ration x1 (kind 2)
    // Construction materials per #121:
    // Storage room floor (70, 106): Steel Sheet x20 (kind 4)
    // Storage room floor (75, 106): Cable Coil x10 (kind 5)
    // Storage room floor (80, 106): Machine Parts x3 (kind 6)
    let item_positions = [
        (70, 90, 1, 1),   // Wrench x1
        (110, 90, 2, 1),  // Ration x1
        (70, 106, 4, 20), // Steel Sheet x20
        (75, 106, 5, 10), // Cable Coil x10
        (80, 106, 6, 3),  // Machine Parts x3
    ];

    for (x, y, kind_id, count) in item_positions {
        let item = world.get_resource::<crate::game::defs::Defs>().map_or_else(
            || item_of_kind(kind_id, count),
            |d| d.new_item(kind_id, count),
        );
        let entity = spawn_with_id(world, (Position::primary(x, y), item));
        entities.push(entity);
    }

    // Reactor at (103, 83) in engineering
    let reactor = spawn_with_id(world, (Position::primary(103, 83), Decoration { kind: 1 }));
    entities.push(reactor);

    DemoScene { player, entities }
}

mod outpost;
mod storage;
pub use outpost::{
    outpost_levels, OUTPOST_HEIGHT, OUTPOST_LADDER, OUTPOST_PORTS, OUTPOST_REACTOR, OUTPOST_RISER,
    OUTPOST_TRANSFORM, OUTPOST_WIDTH,
};
pub use storage::{stock_storage, STOCK};

#[cfg(test)]
mod tests;
