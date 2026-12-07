//! Shared helpers and imports for the engine and system unit tests.

pub(crate) use bevy_ecs::entity::Entity;

pub(crate) use crate::game::engine::*;
pub(crate) use crate::game::grid::{GridId, GridTransform};
pub(crate) use crate::game::pathfinding::{crew_can_enter, find_path};
pub(crate) use crate::game::test_room::{setup_test_room, Crew};
pub(crate) use crate::game::world::{
    Heading, Item, ItemContainer, MoveIntent, MoveSpeed, OpenedDoor, Path, PersistId, Position,
    StepCooldown, TileKind, TileMap, TileState,
};
pub(crate) use crate::launcher::save_system::{load_game, save_game};
pub(crate) use crate::render::{build_snapshot, ui, StarstrataInput};
pub(crate) use tempfile::tempdir;

pub(crate) fn engine_with_test_room() -> GameEngine {
    GameEngine::new_with_test_room()
}

pub(crate) fn player_pos(engine: &GameEngine) -> Position {
    engine.player_position().expect("player position")
}

/// PersistId of the highest-id item of `item_type_id` on the player's tile,
/// if any.
pub(crate) fn ground_item_id_at_player(engine: &mut GameEngine, item_type_id: u16) -> Option<u64> {
    let player = engine.player()?;
    let pos = engine.ecs.get::<Position>(player).copied()?;
    engine
        .ecs
        .query::<(&Position, &Item, &PersistId)>()
        .iter(&engine.ecs)
        .filter(|(p, item, _)| **p == pos && item.item_type_id == item_type_id)
        .map(|(_, _, pid)| pid.0)
        .max()
}

// ---- Crew movement tests (issue #86) ----

pub(crate) fn crew_at(engine: &mut GameEngine, x: u16, y: u16) -> bool {
    engine
        .ecs
        .query::<(&Position, &Crew)>()
        .iter(&engine.ecs)
        .any(|(pos, _)| pos.x == x && pos.y == y)
}

pub(crate) fn crew_path(engine: &mut GameEngine) -> Option<Vec<(u16, u16)>> {
    engine
        .ecs
        .query::<(&Path, &Crew)>()
        .iter(&engine.ecs)
        .next()
        .map(|(path, _)| path.0.iter().map(|s| s.xy()).collect())
}

pub(crate) fn crew_entity_at(engine: &mut GameEngine, x: u16, y: u16) -> Option<Entity> {
    engine
        .ecs
        .query::<(Entity, &Position, &Crew)>()
        .iter(&engine.ecs)
        .find_map(|(e, pos, _)| {
            if pos.x == x && pos.y == y {
                Some(e)
            } else {
                None
            }
        })
}

pub(crate) fn set_crew_path(engine: &mut GameEngine, x: u16, y: u16, path: Vec<(u16, u16)>) {
    if let Some(e) = crew_entity_at(engine, x, y) {
        if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
            p.0 = path
                .into_iter()
                .map(|(x, y)| Position::primary(x, y))
                .collect();
        }
    }
}

pub(crate) fn crew_facing(engine: &mut GameEngine) -> Option<(i8, i8)> {
    engine
        .ecs
        .query::<(&Heading, &Crew)>()
        .iter(&engine.ecs)
        .next()
        .map(|(facing, _)| facing.offset())
}

pub(crate) fn spawn_crew_at(engine: &mut GameEngine, x: u16, y: u16) {
    crate::game::spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(x, y),
            Crew,
            Path(vec![]),
            MoveSpeed { ticks_per_step: 3 },
            StepCooldown(0),
            OpenedDoor(None),
            Heading::S,
        ),
    );
}

pub(crate) fn place_and_work_site(
    engine: &mut GameEngine,
    player: bevy_ecs::entity::Entity,
    _x: u16,
    _y: u16,
    action: crate::game::construction::SiteAction,
    ticks: u16,
) {
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite { action });
    engine.tick();
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    assert!(engine
        .ecs
        .get::<crate::game::world::WorkingOn>(player)
        .is_some());
    for _ in 0..ticks.saturating_sub(1) {
        engine.tick();
    }
}

// ---- Review additions for #121 ----

pub(crate) fn give(engine: &mut GameEngine, player: Entity, kind: u16, count: u16) {
    let item = crate::game::items::item_of_kind(kind, count);
    let _ = engine
        .ecs
        .get_mut::<ItemContainer>(player)
        .unwrap()
        .inventory
        .add_item(item);
}

pub(crate) fn held(engine: &GameEngine, player: Entity, kind: u16) -> u16 {
    engine
        .ecs
        .get::<ItemContainer>(player)
        .unwrap()
        .inventory
        .slots
        .iter()
        .flatten()
        .filter(|i| i.item_type_id == kind)
        .map(|i| i.stack_count)
        .sum()
}

pub(crate) fn sites_at(engine: &mut GameEngine, x: u16, y: u16) -> usize {
    engine
        .ecs
        .query::<(&Position, &crate::game::construction::ConstructionSite)>()
        .iter(&engine.ecs)
        .filter(|(p, _)| p.x == x && p.y == y)
        .count()
}

pub(crate) fn site_progress(engine: &mut GameEngine, x: u16, y: u16) -> Option<u16> {
    engine
        .ecs
        .query::<(&Position, &crate::game::construction::ConstructionSite)>()
        .iter(&engine.ecs)
        .find(|(p, _)| p.x == x && p.y == y)
        .map(|(_, s)| s.progress)
}

/// A second, empty grid beside the test room's, as a ship would be.
pub(crate) fn add_second_grid(engine: &mut GameEngine) -> GridId {
    engine.grids.spawn_grid(
        TileMap::filled(8, 8, TileKind::Floor),
        GridTransform {
            x: 3 << 16,
            y: -(5 << 16),
            angle: 0x4000,
            level: 0,
        },
        false,
    )
}
