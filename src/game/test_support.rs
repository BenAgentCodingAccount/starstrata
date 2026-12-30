//! Shared helpers and imports for the engine and system unit tests.

pub(crate) use bevy_ecs::entity::Entity;

pub(crate) use crate::game::engine::*;
pub(crate) use crate::game::grid::{GridId, GridTransform};
pub(crate) use crate::game::pathfinding::{crew_can_enter, find_path};
pub(crate) use crate::game::test_room::{setup_test_room, Crew};
pub(crate) use crate::game::world::{
    Heading, Item, MoveIntent, MoveSpeed, OpenedDoor, Path, PersistId, Position, StepCooldown,
    TileKind, TileMap, TileState,
};
pub(crate) use crate::launcher::save_system::{load_game, save_game};
pub(crate) use tempfile::tempdir;

pub(crate) fn engine_with_test_room() -> GameEngine {
    GameEngine::new_with_test_room()
}

pub(crate) fn player_pos(engine: &GameEngine) -> Position {
    engine.player_position().expect("player position")
}

/// What a reactor puts out in tests of a network with too little.
pub(crate) const WEAK: u32 = 20;

/// The game's definitions, but for reactors of [`WEAK`] power, so that a few
/// machines are more than one can feed.
pub(crate) fn weak_defs() -> crate::game::Defs {
    let mut defs = crate::game::Defs::builtin().clone();
    let reactor = defs.decorations.iter_mut().find(|d| d.kind == 1).unwrap();
    reactor.power_output = WEAK;
    defs
}

/// Make the reactors of `engine` weak ones ([`weak_defs`]). A game loaded from
/// it has the real ones.
pub(crate) fn weaken_reactors(engine: &mut GameEngine) {
    engine.ecs.insert_resource(weak_defs());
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
            OpenedDoor(Vec::new()),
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

/// Give the player `count` new items of `kind`: into their hands and worn
/// storage, what does not fit on the ground at their feet.
pub(crate) fn give(engine: &mut GameEngine, player: Entity, kind: u16, count: u16) {
    let at = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .unwrap_or_default();
    crate::game::equipment::stock::give(&mut engine.ecs, player, at, kind, count);
}

/// How many of `kind` the player carries (hands, worn and nested).
pub(crate) fn held(engine: &GameEngine, player: Entity, kind: u16) -> u16 {
    let n = crate::game::equipment::carried::count_kind(&engine.ecs, player, kind);
    u16::try_from(n).unwrap_or(u16::MAX)
}

/// Take everything off the player (despawned) and leave them with empty
/// hands and no worn storage.
pub(crate) fn strip(engine: &mut GameEngine, player: Entity) {
    for c in crate::game::equipment::carried(&engine.ecs, player) {
        if let Some(e) = engine.ecs.get_entity_mut(c.item) {
            e.despawn();
        }
    }
    engine
        .ecs
        .entity_mut(player)
        .insert(crate::game::equipment::Equipment::default());
}

/// Leave the player with no room for anything: stripped, a wrench in
/// each hand.
pub(crate) fn fill_hands(engine: &mut GameEngine, player: Entity) {
    strip(engine, player);
    give(engine, player, 1, 2);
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
    engine.grids_mut().spawn_grid(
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

/// Work as it was before skills, for tests of something else: everyone at
/// a plain worker's rate, the possessed at twice it on sites (surgery and
/// aim as their tables say), nothing ever fails.
pub(crate) fn plain_work(engine: &mut GameEngine) {
    use crate::game::defs::{Scale, Work};
    let flat = |base| Scale { base, per_level: 0 };
    let mut defs = engine.ecs.resource_mut::<crate::game::Defs>();
    for work in &mut defs.skills.work {
        let site = !matches!(work.work, Work::Surgery | Work::Shooting);
        work.rate = flat(100);
        work.possessed = flat(if site { 200 } else { 100 });
        work.fail_permille = flat(0);
    }
}

/// Take away every stockpile, so their tints are not among a picture's
/// marks.
pub fn clear_stockpiles(engine: &mut GameEngine) {
    for grid in engine.grids_mut().iter_mut() {
        for (_, level) in grid.levels.iter_mut() {
            level.stockpiles.clear();
        }
    }
}

/// Everything on the system map is known, so nobody sits at a sensor
/// console, and nothing grows in the trays: for tests of crew with nothing to do.
pub fn know_every_site(engine: &mut GameEngine) {
    for site in &mut engine.sector_map_mut().sites {
        site.resolve();
    }
    engine.base_level_mut().trays.clear();
}

/// The crew, by `PersistId`, but for whoever the game starts in.
pub(crate) fn station_crew(engine: &GameEngine) -> Vec<Entity> {
    let crew = crate::game::read::with::<Crew>(&engine.ecs)
        .filter(|(e, _)| !e.contains::<crate::game::test_room::Player>());
    let mut found: Vec<(u64, Entity)> = crew
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, who)| who).collect()
}

/// Bring every ship under way to the last tick of its trip, and tick it.
pub fn skip_the_way(engine: &mut GameEngine) {
    let trips = &mut engine.sector_map_mut().trips;
    if trips.is_empty() {
        return;
    }
    for trip in trips {
        trip.gone = if trip.back { 1 } else { trip.long - 1 };
    }
    engine.tick();
}
