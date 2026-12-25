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
    //   0: Engineer, home (85,81), work (78,98), phase Work, 300 ticks
    //   1: Engineer, home (87,81), work (83,98), phase Home, 225 ticks
    //   2: Quartermaster, home (89,81), work (104,101), phase Work, 150 ticks
    //   3: Quartermaster, home (91,81), work (110,101), phase Home, 75 ticks
    //   5: Medic, home (93,83), work (101,83), phase Work, 190 ticks
    let crew_defs = [
        ((85, 81), RoutineCrewRole::Engineer, Phase::Work, 300),
        ((87, 81), RoutineCrewRole::Engineer, Phase::Home, 225),
        ((89, 81), RoutineCrewRole::Quartermaster, Phase::Work, 150),
        ((91, 81), RoutineCrewRole::Quartermaster, Phase::Home, 75),
        ((93, 83), RoutineCrewRole::Medic, Phase::Work, 190),
    ];
    // Routine 4 is the Assistant's, spawned above.
    let routines = [0u8, 1, 2, 3, 5];
    for (def_index, (pos, role, phase, phase_ticks_left)) in routines.into_iter().zip(&crew_defs) {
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
                    def_index,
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

    // Its storage units are stocked once they exist (`storage.rs`).
    for (x, y, kind_id, count) in LYING {
        let item = world.get_resource::<crate::game::defs::Defs>().map_or_else(
            || item_of_kind(kind_id, count),
            |d| d.new_item(kind_id, count),
        );
        let entity = spawn_with_id(world, (Position::primary(x, y), item));
        if world.contains_resource::<crate::game::Defs>() {
            crate::game::equipment::kit::fill_kit(world, entity);
        }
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

pub mod airlock;
mod crops;
mod derelict;
mod lying;
mod outpost;
pub(crate) mod paint;
pub mod plan;
mod shuttle;
mod station;
mod stockpiles;
mod storage;
pub(crate) use crops::{plan_meals, plant_crops};
pub use derelict::{
    DERELICT_BREACH, DERELICT_HEIGHT, DERELICT_LOOT, DERELICT_PLAN, DERELICT_PORT, DERELICT_RAIDER,
    DERELICT_REACTOR, DERELICT_STORE, DERELICT_TRANSFORM, DERELICT_WIDTH,
};
pub use lying::{LYING, LYING_ON_SHUTTLE};
pub use outpost::{
    outpost_levels, OUTPOST_HEIGHT, OUTPOST_LADDER, OUTPOST_PORTS, OUTPOST_REACTOR, OUTPOST_RISER,
    OUTPOST_TRANSFORM, OUTPOST_WIDTH,
};
pub use shuttle::{
    build_demo_shuttle, SHUTTLE_ENGINES, SHUTTLE_HEIGHT, SHUTTLE_HELM, SHUTTLE_MARGIN,
    SHUTTLE_MINING, SHUTTLE_PLAN, SHUTTLE_PORT, SHUTTLE_REACTORS, SHUTTLE_SENSORS,
    SHUTTLE_TRANSFORM, SHUTTLE_WIDTH, STATION_PORT,
};
pub use station::{
    build_demo_station, STATION_FABRICATOR, STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X,
    STATION_MIN_Y, STATION_PLAN, STATION_REACTOR, STATION_SENSORS, STATION_STOVE,
};
pub use stockpiles::{SHUTTLE_STOCKPILES, STATION_STOCKPILES};
pub use storage::{stock_derelict, stock_shuttle, stock_storage, SHUTTLE_STOCK, STOCK};

#[cfg(test)]
mod tests;
