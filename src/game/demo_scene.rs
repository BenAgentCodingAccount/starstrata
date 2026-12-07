//! Demo scene: showcases the 2D graphics engine with varied tiles and entities.
//!
//! Spawns the player at center plus decorative entities at interesting
//! positions to demonstrate sprite rendering, camera pan/zoom, and tile culling.
//!
//! Intended for `cargo run --features graphics -- --new-game`. The Phase 1
//! test room (`test_room.rs`) is unchanged and still used by tests and `--save`.

use super::test_room::{Crew, Player};
use crate::game::grid::GridTransform;
use crate::game::routine::{CrewRole as RoutineCrewRole, Phase};
use crate::game::world::{
    CrewRole, Decoration, Heading, ItemContainer, MoveSpeed, OpenedDoor, Path, Position, Routine,
    StepCooldown, TileKind, TileMap, Underlay,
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

    // Lamps (Issue #144).
    // Engineering (north-east): 2 lamps next to the cable line at y = 77, so
    // they are on the reactor network and powered. Both tiles are Floor and
    // touch a cable tile at y = 77.
    let _ = tile_map.set_tile(96, 76, TileKind::Lamp);
    let _ = tile_map.set_tile(107, 76, TileKind::Lamp);
    // Each other room: 1 lamp, not wired to any cable, so it starts dark.
    // Crew quarters (north-west): (70, 80).
    let _ = tile_map.set_tile(70, 80, TileKind::Lamp);
    // Storage (south-west): (70, 96).
    let _ = tile_map.set_tile(70, 96, TileKind::Lamp);
    // Sealed room (south-east): (100, 100).
    let _ = tile_map.set_tile(100, 100, TileKind::Lamp);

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
    let player = spawn_with_id(
        world,
        (
            player_pos,
            Player,
            ItemContainer::new(10), // 10-slot inventory
        ),
    );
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
                OpenedDoor(None),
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
        entities.push(entity);
    }

    // Items per #72:
    // Storage (70, 104): Ration x3 (kind 2)
    // Storage (75, 104): Ration x2 (kind 2)
    // Storage (80, 104): Battery x1 (kind 3)
    // Storage (85, 104): Battery x2 (kind 3)
    // Corridor (70, 90): Wrench x1 (kind 1)
    // Corridor (110, 90): Ration x1 (kind 2)
    // Construction materials per #121:
    // Storage room floor (70, 106): Steel Sheet x20 (kind 4)
    // Storage room floor (75, 106): Cable Coil x10 (kind 5)
    // Storage room floor (80, 106): Machine Parts x3 (kind 6)
    let item_positions = [
        (70, 104, 2, 3),  // Ration x3
        (75, 104, 2, 2),  // Ration x2
        (80, 104, 3, 1),  // Battery x1
        (85, 104, 3, 2),  // Battery x2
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TileState;
    use crate::game::{engine::NextPersistId, Item};
    use crate::game::{routine::validate_demo_routines, GameEngine, PlayerCommand};

    #[test]
    fn demo_scene_spawns_player_at_center() {
        let mut world = World::new();
        world.insert_resource(NextPersistId(1));
        let demo = setup_demo_scene(&mut world);
        let pos = world.get::<Position>(demo.player).expect("player position");
        assert_eq!(*pos, Position::primary(90, 90)); // DEMO_ROOM_WIDTH/2 = 90
        assert!(world.get::<Player>(demo.player).is_some());
    }

    #[test]
    fn demo_scene_spawns_entities() {
        let mut world = World::new();
        world.insert_resource(NextPersistId(1));
        let demo = setup_demo_scene(&mut world);
        // 1 Player + 4 Crew + 9 Items + 1 Reactor = 15 total
        assert_eq!(demo.entities.len(), 15);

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

        // Verify 9 Items
        let item_count = demo
            .entities
            .iter()
            .filter(|e| world.get::<Item>(**e).is_some())
            .count();
        assert_eq!(item_count, 9);
    }

    #[test]
    fn demo_scene_items_have_correct_kinds_and_counts() {
        let mut world = World::new();
        world.insert_resource(NextPersistId(1));
        let demo = setup_demo_scene(&mut world);

        // Check item kinds and counts at specific positions
        let mut items: Vec<_> = demo
            .entities
            .iter()
            .filter_map(|e| {
                world
                    .get::<Item>(*e)
                    .map(|i| (i.item_type_id, i.stack_count))
            })
            .collect();

        // Sort by type_id then stack_count for deterministic comparison
        items.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

        // Expected: 3x Ration(2,3), 1x Ration(2,2), 1x Ration(2,1), 1x Battery(3,2), 1x Battery(3,1), 1x Wrench(1,1),
        //           1x Steel Sheet(4,20), 1x Cable Coil(5,10), 1x Machine Parts(6,3)
        let expected = vec![
            (1, 1),  // Wrench
            (2, 1),  // Ration x1
            (2, 2),  // Ration x2
            (2, 3),  // Ration x3
            (3, 1),  // Battery x1
            (3, 2),  // Battery x2
            (4, 20), // Steel Sheet x20
            (5, 10), // Cable Coil x10
            (6, 3),  // Machine Parts x3
        ];

        assert_eq!(items, expected);
    }

    #[test]
    fn demo_underlay_is_space() {
        let engine = GameEngine::new_demo_scene();
        assert_eq!(engine.tile_map().underlay(), Underlay::Space);
    }

    #[test]
    fn demo_tiles_outside_hull_are_space_without_subfloor() {
        let engine = GameEngine::new_demo_scene();
        let tm = engine.tile_map();
        for (x, y) in [(10, 10), (117, 90), (63, 90)] {
            assert_eq!(
                tm.tile(x, y),
                Some(TileKind::Space),
                "({x}, {y}) should be Space"
            );
            assert!(!tm.has_subfloor(x, y), "({x}, {y}) should have no subfloor");
        }
    }

    #[test]
    fn demo_hull_tiles_have_subfloor() {
        let engine = GameEngine::new_demo_scene();
        let tm = engine.tile_map();
        assert_eq!(tm.tile(64, 72), Some(TileKind::Wall));
        assert!(
            tm.has_subfloor(64, 72),
            "(64, 72) hull wall should have subfloor"
        );
        assert_eq!(tm.tile(100, 80), Some(TileKind::Floor));
        assert!(
            tm.has_subfloor(100, 80),
            "(100, 80) floor should have subfloor"
        );
    }

    #[test]
    fn demo_no_entity_on_space_tile() {
        let mut engine = GameEngine::new_demo_scene();
        let state = engine.sim_state();
        for entity in &state.entities {
            if let Some((grid, x, y, z)) = entity.position {
                let tm = &engine
                    .grids
                    .get(crate::game::GridId(grid))
                    .and_then(|g| g.level(z))
                    .expect("entity level exists")
                    .tile_map;
                assert_ne!(
                    tm.tile(x, y),
                    Some(TileKind::Space),
                    "entity id {} at ({}, {}) must not stand on a Space tile",
                    entity.id,
                    x,
                    y
                );
            }
        }
    }

    #[test]
    fn demo_validate_demo_routines_passes() {
        let engine = GameEngine::new_demo_scene();
        assert!(
            validate_demo_routines(engine.tile_map()),
            "demo routines must validate"
        );
    }

    #[test]
    fn demo_shuttle_starts_docked_with_air_and_power() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        assert_eq!(engine.grids.len(), 2);
        let ship = engine.grids.get(crate::game::GridId(1)).expect("shuttle");
        assert!(!ship.anchored);
        assert_eq!(ship.transform, SHUTTLE_TRANSFORM);
        assert_eq!(
            ship.level(0).unwrap().tile_map.tile(0, 6),
            Some(TileKind::Airlock)
        );
        assert_eq!(
            ship.level(0).unwrap().tile_map.tile(3, 1),
            Some(TileKind::Helm)
        );
        let link = engine.grids.docks.parent_link(ship.id).expect("docked");
        assert_eq!(link.parent.grid, crate::game::GridId::PRIMARY);
        assert_eq!(
            (link.parent.tile, link.child.tile),
            (STATION_PORT, SHUTTLE_PORT)
        );
        // Both lamps hang on the reactor's cable run and are powered.
        assert!(ship.level(0).unwrap().power.powered.contains(&(2, 3)));
        assert!(ship.level(0).unwrap().power.powered.contains(&(5, 9)));
        assert!(
            ship.level(0).unwrap().light.light(5, 4).level > 0,
            "the cabin is lit"
        );
        // The cabin holds air.
        assert!(ship.level(0).unwrap().atmos.mix(5, 4).pressure_pa() > 90_000);
    }

    /// Put the player on `pos`, facing `facing`.
    fn place_player(engine: &mut GameEngine, pos: Position, facing: Heading) {
        let player = engine.player().expect("player");
        engine.ecs.entity_mut(player).insert((pos, facing));
    }

    fn step(engine: &mut GameEngine, command: PlayerCommand) {
        engine.enqueue(command);
        engine.tick();
    }

    fn east() -> PlayerCommand {
        PlayerCommand::Move(crate::game::MoveIntent::new(1, 0))
    }

    fn west() -> PlayerCommand {
        PlayerCommand::Move(crate::game::MoveIntent::new(-1, 0))
    }

    #[test]
    fn the_player_walks_through_the_dock_both_ways() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = crate::game::GridId(1);
        let station = crate::game::GridId::PRIMARY;
        place_player(&mut engine, Position::new(station, 115, 90, 0), Heading::E);
        // Both ports start sealed.
        step(&mut engine, east());
        assert_eq!(
            engine.player_position().unwrap(),
            Position::new(station, 115, 90, 0)
        );
        step(&mut engine, PlayerCommand::Interact); // unseal the station port
        step(&mut engine, east());
        assert_eq!(
            engine.player_position().unwrap(),
            Position::new(station, 116, 90, 0)
        );
        // Heading out of the station port, E works the ship's port across.
        step(&mut engine, PlayerCommand::Interact);
        let ship_port = engine
            .grids
            .get(ship)
            .unwrap()
            .level(0)
            .unwrap()
            .tile_map
            .state(0, 6);
        assert_eq!(ship_port, Some(TileState::Airlock { sealed: false }));
        step(&mut engine, east());
        assert_eq!(
            engine.player_position().unwrap(),
            Position::new(ship, 0, 6, 0)
        );
        assert_eq!(engine.player_facing(), Some(Heading::E));
        step(&mut engine, east());
        assert_eq!(
            engine.player_position().unwrap(),
            Position::new(ship, 1, 6, 0)
        );
        // And back.
        step(&mut engine, west());
        step(&mut engine, west());
        assert_eq!(
            engine.player_position().unwrap(),
            Position::new(station, 116, 90, 0)
        );
    }

    #[test]
    fn air_crosses_an_open_dock_and_does_not_leak() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = crate::game::GridId(1);
        for (g, (x, y)) in [
            (crate::game::GridId::PRIMARY, STATION_PORT),
            (ship, SHUTTLE_PORT),
        ] {
            let map = &mut engine
                .grids
                .get_mut(g)
                .unwrap()
                .level_mut(0)
                .unwrap()
                .tile_map;
            let _ = map.set_state(x, y, TileState::Airlock { sealed: false });
        }
        // Empty the ship's cabin: station air flows in through the ports.
        let empty = crate::game::atmosphere::GasMix::empty();
        {
            let s = engine.grids.get_mut(ship).unwrap();
            for y in 0..SHUTTLE_HEIGHT {
                for x in 0..SHUTTLE_WIDTH {
                    let _ = s.level_mut(0).unwrap().atmos.set_mix(x, y, empty);
                }
            }
        }
        let total = |engine: &GameEngine| -> u64 {
            engine
                .grids
                .iter()
                .map(|g| {
                    let mut sum = 0;
                    for y in 0..g.level(0).unwrap().tile_map.height() {
                        for x in 0..g.level(0).unwrap().tile_map.width() {
                            sum += g.level(0).unwrap().atmos.mix(x, y).total();
                        }
                    }
                    sum
                })
                .sum()
        };
        let before = total(&engine);
        for _ in 0..200 {
            engine.tick();
        }
        let cabin = engine
            .grids
            .get(ship)
            .unwrap()
            .level(0)
            .unwrap()
            .atmos
            .mix(5, 4)
            .total();
        assert!(cabin > 0, "air reached the cabin");
        // Nothing leaked out of the open station port into space.
        assert_eq!(total(&engine), before);
    }

    #[test]
    fn a_cable_at_each_port_joins_the_power_networks() {
        let mut engine = GameEngine::new_demo_scene();
        let station = crate::game::GridId::PRIMARY;
        // A lamp on the station by its port, wired only to the port.
        {
            let map = &mut engine
                .grids
                .get_mut(station)
                .unwrap()
                .level_mut(0)
                .unwrap()
                .tile_map;
            let _ = map.set_tile(115, 90, TileKind::Cable);
            let _ = map.set_tile(115, 89, TileKind::Lamp);
        }
        engine.tick();
        let station_power = &engine.grids.get(station).unwrap().level(0).unwrap().power;
        assert!(
            station_power.powered.contains(&(115, 89)),
            "fed by the shuttle's reactor"
        );
        // Undocked, the lamp has no supply.
        take_the_helm(&mut engine);
        step(&mut engine, PlayerCommand::Undock);
        assert_eq!(engine.take_notice(), Some("Undocked"));
        let station_power = &engine.grids.get(station).unwrap().level(0).unwrap().power;
        assert!(!station_power.powered.contains(&(115, 89)));
    }

    /// Items in a port don't keep it from undocking: the port seals and
    /// pushes them out.
    #[test]
    fn undocking_pushes_items_out_of_the_port() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = crate::game::GridId(1);
        let (px, py) = SHUTTLE_PORT;
        let port = Position::new(ship, px, py, 0);
        let item = engine.spawn_with_id((port, crate::game::items::item_of_kind(1, 3)));
        take_the_helm(&mut engine);
        step(&mut engine, PlayerCommand::Undock);
        assert_eq!(engine.take_notice(), Some("Undocked"));
        let at = *engine.ecs.get::<Position>(item).unwrap();
        assert_ne!(at, port, "pushed out of the sealed port");
        let map = &engine.grids.get(ship).unwrap().level(0).unwrap().tile_map;
        assert!(!map.is_blocked(at.x, at.y));
    }

    /// A port taken down while docked takes the link with it: nobody can
    /// step across from the floor left behind.
    #[test]
    fn deconstructing_a_docked_port_drops_the_link() {
        let mut engine = GameEngine::new_demo_scene();
        assert_eq!(engine.grids.docks.links().len(), 1);
        let (px, py) = STATION_PORT;
        engine
            .tile_map_mut()
            .set_tile(px, py, TileKind::Floor)
            .unwrap();
        engine.tick();
        assert!(engine.grids.docks.links().is_empty());
        let floor = Position::primary(px, py);
        assert_eq!(engine.grids.docks.step_across(floor, (1, 0)), None);
    }

    /// Put the player at the shuttle's helm and take it.
    fn take_the_helm(engine: &mut GameEngine) {
        let ship = crate::game::GridId(1);
        let (hx, hy) = SHUTTLE_HELM;
        place_player(engine, Position::new(ship, hx, hy + 1, 0), Heading::N);
        step(engine, PlayerCommand::Interact);
        assert_eq!(engine.take_notice(), Some("At the helm"));
    }

    #[test]
    fn undock_and_dock_again_from_the_helm() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = crate::game::GridId(1);
        // Away from the helm, the helm commands are refused.
        place_player(&mut engine, Position::new(ship, 5, 4, 0), Heading::E);
        step(&mut engine, PlayerCommand::Undock);
        assert_eq!(engine.take_notice(), Some("Take the helm first"));
        assert!(engine.grids.docks.parent_link(ship).is_some());
        take_the_helm(&mut engine);
        assert!(engine.piloted_grid_docked());
        // Someone in the port keeps it from undocking.
        let crew = engine
            .ecs
            .query_filtered::<Entity, bevy_ecs::query::With<Crew>>()
            .iter(&engine.ecs)
            .next()
            .expect("demo crew");
        let (px, py) = SHUTTLE_PORT;
        engine.ecs.entity_mut(crew).insert((
            Position::new(ship, px, py, 0),
            crate::game::world::Path(vec![]),
        ));
        step(&mut engine, PlayerCommand::Undock);
        assert_eq!(engine.take_notice(), Some("The port is not clear"));
        engine
            .ecs
            .entity_mut(crew)
            .insert(Position::new(ship, 5, 8, 0));
        step(&mut engine, PlayerCommand::Undock);
        assert_eq!(engine.take_notice(), Some("Undocked"));
        assert!(engine.grids.docks.links().is_empty());
        // The shuttle has not moved, so it is still in range.
        assert_eq!(engine.dock_check(), Ok(()));
        step(&mut engine, PlayerCommand::Dock);
        assert_eq!(engine.take_notice(), Some("Docked"));
        assert!(engine.grids.docks.parent_link(ship).is_some());
        // Fly away and the station port is out of range.
        step(&mut engine, PlayerCommand::Undock);
        step(
            &mut engine,
            PlayerCommand::Helm {
                forward: 0,
                strafe: 1,
                turn: 0,
            },
        );
        for _ in 0..20 {
            engine.tick();
        }
        assert_eq!(engine.dock_check(), Err("No free port in range"));
        step(&mut engine, PlayerCommand::Dock);
        assert_eq!(engine.take_notice(), Some("No free port in range"));
        // Fly back and dock again.
        step(
            &mut engine,
            PlayerCommand::Helm {
                forward: 0,
                strafe: -1,
                turn: 0,
            },
        );
        for _ in 0..20 {
            engine.tick();
        }
        step(
            &mut engine,
            PlayerCommand::Helm {
                forward: 0,
                strafe: 0,
                turn: 0,
            },
        );
        step(&mut engine, PlayerCommand::Dock);
        assert_eq!(engine.take_notice(), Some("Docked"));
        let shuttle = engine.grids.get(ship).unwrap();
        assert_eq!(shuttle.transform, SHUTTLE_TRANSFORM);
    }

    #[test]
    fn crew_on_the_shuttle_walk_home_across_the_dock() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = crate::game::GridId(1);
        for (g, (x, y)) in [
            (crate::game::GridId::PRIMARY, STATION_PORT),
            (ship, SHUTTLE_PORT),
        ] {
            let map = &mut engine
                .grids
                .get_mut(g)
                .unwrap()
                .level_mut(0)
                .unwrap()
                .tile_map;
            let _ = map.set_state(x, y, TileState::Airlock { sealed: false });
        }
        let crew = engine
            .ecs
            .query_filtered::<Entity, bevy_ecs::query::With<Crew>>()
            .iter(&engine.ecs)
            .next()
            .expect("demo crew");
        engine.ecs.entity_mut(crew).insert((
            Position::new(ship, 5, 4, 0),
            crate::game::world::Path(vec![]),
        ));
        let mut crossed = false;
        for _ in 0..600 {
            engine.tick();
            if engine.ecs.get::<Position>(crew).unwrap().grid == crate::game::GridId::PRIMARY {
                crossed = true;
                break;
            }
        }
        assert!(crossed, "the crew member walked back onto the station");
    }

    #[test]
    fn saves_keep_the_dock() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state());
        assert_eq!(loaded.grids.docks.links(), engine.grids.docks.links());
        loaded.tick();
        engine.tick();
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    }

    #[test]
    fn debug_boarding_moves_the_player_between_grids() {
        let mut engine = GameEngine::new_demo_scene();
        engine.enqueue(PlayerCommand::DebugBoardNextGrid);
        engine.tick();
        let on_ship = engine.player_position().expect("player");
        assert_eq!(on_ship.grid, crate::game::GridId(1));
        assert_eq!(on_ship.xy(), (4, 6), "the shuttle's centre tile");
        assert_eq!(engine.view_grid().id, crate::game::GridId(1));
        // The player walks on the shuttle's tiles now.
        engine.enqueue(PlayerCommand::Move(crate::game::MoveIntent::new(1, 0)));
        engine.tick();
        assert_eq!(engine.player_position().unwrap().xy(), (5, 6));
        // Boarding again wraps round to the station.
        engine.enqueue(PlayerCommand::DebugBoardNextGrid);
        engine.tick();
        let back = engine.player_position().unwrap();
        assert_eq!(back.grid, crate::game::GridId::PRIMARY);
        // Saves keep the command and the player's grid.
        engine.enqueue(PlayerCommand::DebugBoardNextGrid);
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state());
        loaded.tick();
        engine.tick();
        assert_eq!(loaded.player_position(), engine.player_position());
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    }
}
