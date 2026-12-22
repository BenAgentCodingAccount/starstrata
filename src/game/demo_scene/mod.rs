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
use crate::game::routine::{CrewRole as RoutineCrewRole, Phase};
use crate::game::world::{
    CrewRole, Decoration, Heading, MoveSpeed, OpenedDoor, Path, Position, Routine, StepCooldown,
    TileMap,
};
use crate::game::{item_of_kind, spawn_with_id};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

/// The role of whoever the game starts in.
const ASSISTANT: RoutineCrewRole = RoutineCrewRole::Assistant;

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
    // One of the crew, an Assistant with a bunk of their own (routine 4):
    // let go of, they work and keep their shifts like the rest. `Player`
    // only says whose body the game starts in.
    let player = spawn_with_id(
        world,
        (
            player_pos,
            Player,
            Crew,
            CrewRole(ASSISTANT),
            Path(vec![]),
            MoveSpeed::CREW,
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
            Routine {
                def_index: 4,
                phase: Phase::Work,
                phase_ticks_left: 260,
                idle_ticks_left: 0,
                replan_ticks_left: 0,
            },
        ),
    );
    dress(world, player, Who::Crew, Some(ASSISTANT));
    crate::game::skills::give(world, player, Who::Crew, Some(ASSISTANT));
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
                MoveSpeed::CREW,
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
        crate::game::skills::give(world, entity, Who::Crew, Some(*role));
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

    // Engineering's reactor
    let (rx, ry) = STATION_REACTOR;
    let reactor = spawn_with_id(world, (Position::primary(rx, ry), Decoration { kind: 1 }));
    entities.push(reactor);

    // Everyone starts whole and unhurt.
    crate::game::medical::give_bodies(world);

    DemoScene { player, entities }
}

mod derelict;
mod outpost;
pub mod plan;
mod shuttle;
mod station;
mod stockpiles;
mod storage;
pub use derelict::{
    DERELICT_BREACH, DERELICT_HEIGHT, DERELICT_LOOT, DERELICT_PLAN, DERELICT_PORT, DERELICT_RAIDER,
    DERELICT_REACTOR, DERELICT_STORE, DERELICT_TRANSFORM, DERELICT_WIDTH,
};
pub use outpost::{
    outpost_levels, OUTPOST_HEIGHT, OUTPOST_LADDER, OUTPOST_PORTS, OUTPOST_REACTOR, OUTPOST_RISER,
    OUTPOST_TRANSFORM, OUTPOST_WIDTH,
};
pub use shuttle::{
    build_demo_shuttle, SHUTTLE_HEIGHT, SHUTTLE_HELM, SHUTTLE_MARGIN, SHUTTLE_PLAN, SHUTTLE_PORT,
    SHUTTLE_REACTOR, SHUTTLE_TRANSFORM, SHUTTLE_WIDTH, STATION_PORT,
};
pub use station::{
    build_demo_station, STATION_FABRICATOR, STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X,
    STATION_MIN_Y, STATION_PLAN, STATION_REACTOR, STATION_TELESCOPE,
};
pub use stockpiles::{SHUTTLE_STOCKPILES, STATION_STOCKPILES};
pub use storage::{stock_derelict, stock_storage, STOCK};

#[cfg(test)]
mod tests;
