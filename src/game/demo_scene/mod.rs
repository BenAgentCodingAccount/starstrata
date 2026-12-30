//! The tests' scene: a small station that stays as it is, so that a test can
//! name its tiles. A new game starts at another ([`crate::game::home`]).
//!
//! Spawns the player at center plus decorative entities at interesting
//! positions to demonstrate sprite rendering, camera pan/zoom, and tile culling.
//!
//! Intended for `cargo run --features graphics -- --new-game`. The Phase 1
//! test room (`test_room.rs`) is unchanged and still used by tests and `--save`.

use crate::game::routine::CrewRole as RoutineCrewRole;
use crate::game::scene::spawn_crew;
use crate::game::world::{Decoration, Position, TileMap};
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

    // One of the crew, an Assistant with a bunk of their own (routine 4), in
    // the middle of the corridor: let go of, they work and keep their shifts
    // like the rest. `Player` only says whose body the game starts in.
    let player_pos = Position::primary(width / 2, height / 2);
    let player = spawn_crew(world, player_pos, ASSISTANT, 4, true);
    entities.push(player);

    // Crew: spawn at home bunks with roles and routines per #87.
    // Demo routines:
    //   0: Engineer, home (85,81), work (78,98)
    //   1: Engineer, home (87,81), work (83,98)
    //   2: Quartermaster, home (89,81), work (104,101)
    //   3: Quartermaster, home (91,81), work (110,101)
    //   5: Medic, home (93,83), work (101,83)
    let crew_defs = [
        ((85, 81), RoutineCrewRole::Engineer),
        ((87, 81), RoutineCrewRole::Engineer),
        ((89, 81), RoutineCrewRole::Quartermaster),
        ((91, 81), RoutineCrewRole::Quartermaster),
        ((93, 83), RoutineCrewRole::Medic),
    ];
    // Routine 4 is the Assistant's, spawned above.
    let routines = [0u8, 1, 2, 3, 5];
    for (def_index, (pos, role)) in routines.into_iter().zip(&crew_defs) {
        let at = Position::primary(pos.0, pos.1);
        entities.push(spawn_crew(world, at, *role, def_index, false));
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
mod build;
mod crops;
mod decor;
mod derelict;
mod lying;
pub mod morgue;
mod outpost;
pub(crate) mod paint;
pub mod pier;
pub mod plan;
mod shapes;
mod shuttle;
mod station;
mod stockpiles;
mod storage;
pub(crate) use crops::{plan_meals, plant_crops};
pub(crate) use decor::decorate_station;
pub use derelict::{
    DERELICT_BREACH, DERELICT_HEIGHT, DERELICT_LOOT, DERELICT_PLAN, DERELICT_PORT, DERELICT_RAIDER,
    DERELICT_REACTOR, DERELICT_STORE, DERELICT_TRANSFORM, DERELICT_WIDTH,
};
pub use lying::{LYING, LYING_ON_SHUTTLE};
pub use outpost::{
    outpost_levels, OUTPOST_HEIGHT, OUTPOST_LADDER, OUTPOST_PORTS, OUTPOST_REACTOR, OUTPOST_RISER,
    OUTPOST_TRANSFORM, OUTPOST_WIDTH,
};
pub(crate) use shapes::{shape_grid, slant_hull};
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
