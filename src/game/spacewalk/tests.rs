use bevy_ecs::entity::Entity;

use super::*;
use crate::game::demo_scene::{SHUTTLE_HELM, SHUTTLE_PORT, STATION_MIN_X};
use crate::game::dock::undock;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::medical::Body;
use crate::game::test_support::*;
use crate::game::world::{Heading, PlayerCommand, StepCooldown, TileState};
use crate::game::GridId;

pub(super) const SHIP: GridId = GridId(1);

#[test]
fn indoors_an_open_visor_breathes_the_room_and_leaves_the_tank_full() {
    use crate::game::medical::gear::{tank_gas, worn, VisorOpen};
    use crate::game::medical::Body;
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    suit_up(&mut engine, who);
    let mut act = |command| {
        engine.enqueue(command);
        engine.tick();
    };
    act(PlayerCommand::ToggleInternals);
    act(PlayerCommand::ToggleHelmetSeal { sealed: false });
    // It takes a shut visor to breathe from the tank.
    act(PlayerCommand::ToggleInternals);
    let tank = worn(&engine.ecs, who).tank.unwrap();
    let full = tank_gas(&engine.ecs, tank).total();
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(tank_gas(&engine.ecs, tank).total(), full);
    let body = engine.ecs.get::<Body>(who).unwrap();
    assert_eq!((body.oxy, body.internals), (0, false));
    assert!(!is_suited(&engine.ecs, who));
    // Saved open, it is open.
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert!(!is_suited(&loaded.ecs, loaded.player().unwrap()));
    // Let go of, they shut it.
    engine.release_player();
    engine.tick();
    assert!(engine.ecs.get::<VisorOpen>(who).is_none() && is_suited(&engine.ecs, who));
}

#[test]
fn stepping_out_shuts_the_visor_but_one_opened_out_there_stays_open() {
    use crate::game::medical::gear::VisorOpen;
    let mut engine = GameEngine::new_demo_scene();
    let lock = Position::primary(crate::game::demo_scene::STATION_MIN_X, 90);
    let who = put(&mut engine, lock, Heading::W);
    suit_up(&mut engine, who);
    let open = |e: &GameEngine| e.ecs.get::<VisorOpen>(who).is_some();
    let mut act = |command| {
        engine.enqueue(command);
        (0..5).for_each(|_| engine.tick());
        open(&engine)
    };
    assert!(act(PlayerCommand::ToggleHelmetSeal { sealed: false }));
    let west = PlayerCommand::Move(crate::game::world::MoveIntent::left());
    assert!(!act(west), "out it shuts");
    assert!(act(PlayerCommand::ToggleHelmetSeal { sealed: false }));
    let south = PlayerCommand::Move(crate::game::world::MoveIntent::down());
    assert!(act(south), "as they chose");
    assert!(is_outside(
        engine.grids(),
        engine.player_position().unwrap()
    ));
}

/// The station's own airlock, at the corridor's west end, and the door
/// into the corridor behind it.
pub(super) const LOCK: (u16, u16) = (STATION_MIN_X, 90);
const INNER_DOOR: (u16, u16) = (STATION_MIN_X + 6, 90);

pub(super) fn put(engine: &mut GameEngine, at: Position, facing: Heading) -> Entity {
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((at, facing));
    player
}

/// Do `command` once the wait after the last step is over.
pub(super) fn act(engine: &mut GameEngine, command: PlayerCommand) -> Position {
    let player = engine.player().unwrap();
    while engine
        .ecs
        .get::<StepCooldown>(player)
        .is_some_and(|c| c.0 > 0)
    {
        engine.tick();
    }
    engine.enqueue(command);
    engine.tick();
    engine.player_position().unwrap()
}

fn go(engine: &mut GameEngine, intent: MoveIntent) -> Position {
    act(engine, PlayerCommand::Move(intent))
}

/// The demo with the shuttle undocked, its port unsealed.
pub(super) fn undocked() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.transform.x += 5 * TILE;
    let (x, y) = SHUTTLE_PORT;
    let open = TileState::Airlock { sealed: false };
    let map = &mut ship.level_mut(0).unwrap().tile_map;
    map.set_state(x, y, open).unwrap();
    engine
}

/// Give `who` one `kind` in `slot`; what was there goes on the floor.
fn wear(engine: &mut GameEngine, who: Entity, slot: EquipSlot, kind: u16, count: u16) {
    let item = engine.defs().new_item(kind, count);
    let item = engine.spawn_with_id(item);
    let here = *engine.ecs.get::<Position>(who).unwrap();
    let mut worn = engine.ecs.get_mut::<Equipment>(who).unwrap();
    let old = worn.get(slot);
    worn.set(slot, Some(item));
    if let Some(old) = old {
        engine.ecs.entity_mut(old).insert(here);
    }
}

/// Put an EVA suit and helmet, a mask and a full tank on `who`.
pub(crate) fn suit_up(engine: &mut GameEngine, who: Entity) {
    wear(engine, who, EquipSlot::OuterSuit, 27, 1);
    wear(engine, who, EquipSlot::Head, 28, 1);
    wear(engine, who, EquipSlot::Mask, 12, 1);
    wear(engine, who, EquipSlot::Back, 22, 1);
}

#[test]
fn a_person_walks_out_of_the_port_and_along_the_hull_but_not_away_from_it() {
    let mut engine = undocked();
    let (px, py) = SHUTTLE_PORT;
    let at = |x, y| Position::new(SHIP, x, y, 0);
    put(&mut engine, at(px, py), Heading::W);
    assert_eq!(go(&mut engine, MoveIntent::left()), at(px - 1, py));
    // A second tile out there is nothing to hold.
    assert_eq!(go(&mut engine, MoveIntent::left()), at(px - 1, py));
    assert_eq!(go(&mut engine, MoveIntent::up()), at(px - 1, py - 1));
    // The hull itself still blocks.
    assert_eq!(go(&mut engine, MoveIntent::right()), at(px - 1, py - 1));
    // Up to the corner and round it, holding on by the corner tile.
    for y in (1..py - 1).rev() {
        assert_eq!(go(&mut engine, MoveIntent::up()), at(px - 1, y));
    }
    assert_eq!(go(&mut engine, MoveIntent::right()), at(px, 1));
}

#[test]
fn someone_outside_goes_where_the_ship_goes() {
    let mut engine = undocked();
    let (px, py) = SHUTTLE_PORT;
    let out = Position::new(SHIP, px - 1, py, 0);
    let player = put(&mut engine, out, Heading::E);
    engine.release_player();
    let (hx, hy) = SHUTTLE_HELM;
    let pilot = crate::game::test_support::station_crew(&engine)[0];
    engine
        .ecs
        .entity_mut(pilot)
        .insert((Position::new(SHIP, hx, hy + 1, 0), Heading::N));
    engine.set_player(pilot);
    act(&mut engine, PlayerCommand::Interact);
    let from = engine.grids().get(SHIP).unwrap().transform;
    let thrust = PlayerCommand::Helm {
        forward: 0,
        strafe: 1,
        turn: 0,
    };
    act(&mut engine, thrust);
    assert_ne!(engine.grids().get(SHIP).unwrap().transform, from);
    assert_eq!(engine.ecs.get::<Position>(player).unwrap().grid, SHIP);
}

#[test]
fn nobody_steps_into_another_grids_hull() {
    // Docked, the shuttle's west side lies against the station's hull.
    let engine = GameEngine::new_demo_scene();
    let (px, py) = SHUTTLE_PORT;
    let beside = Position::new(SHIP, px - 1, py - 1, 0);
    let above = beside.with_xy(px - 1, py - 2);
    assert!(is_outside(engine.grids(), beside));
    assert!(!can_step(engine.grids(), engine.defs(), above, beside));
    // Flown clear, the same tile is free.
    let engine = undocked();
    assert!(can_step(engine.grids(), engine.defs(), above, beside));
}

#[test]
fn someone_whose_hold_went_can_drift_back_to_the_hull() {
    let engine = GameEngine::new_demo_scene();
    let (grids, defs) = (engine.grids(), engine.defs());
    let hull = STATION_MIN_X;
    let at = |out: u16| Position::primary(hull - out, 80);
    assert!(can_step(grids, defs, at(2), at(1)));
    assert!(can_step(grids, defs, at(5), at(4)), "adrift: any way");
    assert!(!can_step(grids, defs, at(1), at(2)), "held: not away");
}

#[test]
fn space_hurts_without_a_suit_and_not_in_one() {
    let blood_and_burns = |suited: bool| {
        let mut engine = GameEngine::new_demo_scene();
        let out = Position::primary(STATION_MIN_X - 1, 90);
        let player = put(&mut engine, out, Heading::E);
        if suited {
            suit_up(&mut engine, player);
            engine.enqueue(PlayerCommand::ToggleInternals);
        }
        for _ in 0..100 {
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(out), "stays out there");
        let body = engine.ecs.get::<Body>(player).unwrap();
        body.health(&engine.defs().medical)
    };
    let (bare, suited) = (blood_and_burns(false), blood_and_burns(true));
    assert!(suited > bare, "suited {suited}, bare {bare}");
}

#[test]
fn the_stations_airlock_lets_someone_out_and_keeps_the_corridors_air() {
    let mut engine = GameEngine::new_demo_scene();
    let corridor = |e: &GameEngine| e.base_level().atmos.mix(70, 90).pressure_pa();
    let before = corridor(&engine);
    let (lx, ly) = LOCK;
    let (dx, dy) = INNER_DOOR;
    assert_eq!(engine.tile_map().tile(dx, dy), Some(TileKind::Door));
    put(&mut engine, Position::primary(lx + 1, ly), Heading::W);
    act(&mut engine, PlayerCommand::Interact);
    assert_eq!(
        go(&mut engine, MoveIntent::left()),
        Position::primary(lx, ly)
    );
    assert_eq!(
        go(&mut engine, MoveIntent::left()),
        Position::primary(lx - 1, ly)
    );
    for _ in 0..200 {
        engine.tick();
    }
    assert!(engine.base_level().atmos.mix(lx + 1, ly).pressure_pa() < before * 6 / 10);
    assert!(corridor(&engine) > before * 9 / 10, "the door holds it in");
}

#[test]
fn unsuited_they_cycle_the_sealed_airlock_out_and_back_in() {
    let mut engine = GameEngine::new_demo_scene();
    let (lx, ly) = LOCK;
    let sealed = Some(TileState::Airlock { sealed: true });
    let who = put(&mut engine, Position::primary(lx + 1, ly), Heading::W);
    assert!(!is_suited(&engine.ecs, who));
    let chamber = |e: &GameEngine| e.base_level().atmos.mix(lx + 1, ly).pressure_pa();
    let before = chamber(&engine);
    for (way, x) in [
        (MoveIntent::left(), lx),
        (MoveIntent::left(), lx - 1),
        (MoveIntent::right(), lx),
        (MoveIntent::right(), lx + 1),
    ] {
        assert_eq!(go(&mut engine, way), Position::primary(x, ly));
        assert_eq!(engine.tile_map().state(lx, ly), sealed);
    }
    assert!(chamber(&engine) > before * 95 / 100, "no air got out");
    // Nobody in control of them, they don't without a suit.
    engine.release_player();
    engine.enqueue_for(who, PlayerCommand::Move(MoveIntent::left()));
    engine.tick();
    assert_ne!(
        engine.ecs.get::<Position>(who),
        Some(&Position::primary(lx, ly))
    );
}

#[test]
fn let_go_of_outside_they_find_their_way_back_in() {
    let mut engine = GameEngine::new_demo_scene();
    let (lx, ly) = LOCK;
    let open = TileState::Airlock { sealed: false };
    engine.tile_map_mut().set_state(lx, ly, open).unwrap();
    let out = Position::primary(lx - 1, ly - 4);
    let who = put(&mut engine, out, Heading::E);
    suit_up(&mut engine, who);
    engine.release_player();
    for _ in 0..400 {
        engine.tick();
    }
    let at = *engine.ecs.get::<Position>(who).unwrap();
    assert_ne!(at, out, "back to their shift, the way they came");
    assert!(engine.order(
        who,
        crate::game::pawn_orders::PawnOrder::Move(Position::primary(70, 90))
    ));
    let there = Position::primary(70, 90);
    let arrived = (0..800).any(|_| {
        engine.tick();
        engine.ecs.get::<Position>(who) == Some(&there)
    });
    assert!(arrived);
}

#[test]
fn crew_inside_never_plan_a_way_through_space() {
    let mut engine = GameEngine::new_demo_scene();
    let (lx, ly) = LOCK;
    let open = TileState::Airlock { sealed: false };
    engine.tile_map_mut().set_state(lx, ly, open).unwrap();
    let way = crate::game::pathfinding::find_path_across(
        engine.grids(),
        engine.defs(),
        Position::primary(70, 90),
        Position::primary(lx - 1, ly),
    );
    assert_eq!(way, None);
}

#[test]
fn someone_outside_builds_on_the_hull_and_is_saved_out_there() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = undocked();
    let (px, py) = SHUTTLE_PORT;
    let here = Position::new(SHIP, px - 1, py - 2, 0);
    let player = put(&mut engine, here, Heading::N);
    suit_up(&mut engine, player);
    engine.enqueue(PlayerCommand::ToggleInternals);
    wear(&mut engine, player, EquipSlot::LeftHand, 4, 5);
    let action = SiteAction::Build(Structure::Subfloor);
    act(&mut engine, PlayerCommand::PlaceSite { action });
    act(&mut engine, PlayerCommand::Interact);
    for _ in 0..600 {
        engine.tick();
    }
    let ship = engine.grids().get(SHIP).unwrap();
    let map = &ship.level(0).unwrap().tile_map;
    assert_eq!(map.tile(here.x, here.y - 1), Some(TileKind::Subfloor));
    assert_eq!(engine.player_position(), Some(here));
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.player_position(), Some(here));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
