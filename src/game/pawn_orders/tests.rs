use super::*;
use crate::game::construction::Structure;
use crate::game::construction::WORK_PER_TICK;
use crate::game::medical::DamageKind;
use crate::game::test_support::*;
use crate::game::world::{PlayerCommand, WorkingOn};
use crate::game::GameEngine;

/// The test room with a crew member at (2, 2) and nobody possessed.
fn room() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    spawn_crew_at(&mut engine, 2, 2);
    let who = crew_entity_at(&mut engine, 2, 2).unwrap();
    let equipment = crate::game::equipment::Equipment::default();
    engine.ecs.entity_mut(who).insert(equipment);
    engine.release_player();
    engine.tick();
    (engine, who)
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

fn busy(engine: &GameEngine, who: Entity) -> bool {
    engine.ecs.get::<OrderQueue>(who).is_some()
}

/// Tick until `who` has done all their orders.
fn finish(engine: &mut GameEngine, who: Entity) {
    for _ in 0..400 {
        if !busy(engine, who) {
            return;
        }
        engine.tick();
    }
    panic!("still at it: {:?}", engine.ecs.get::<OrderQueue>(who));
}

fn tile(engine: &GameEngine, x: u16, y: u16) -> TileKind {
    engine.tile_map().tile(x, y).unwrap()
}

fn build(structure: Structure, x: u16, y: u16) -> PawnOrder {
    PawnOrder::Build {
        action: SiteAction::Build(structure),
        at: Position::primary(x, y),
    }
}

fn hurt(engine: &mut GameEngine, who: Entity) {
    let command = PlayerCommand::DebugHurt {
        kind: DamageKind::Toxin,
        part: None,
        amount: 20_000,
    };
    engine.enqueue_for(who, command);
    engine.tick();
}

#[test]
fn moves_are_walked_in_turn_then_they_stay_a_moment() {
    let (mut engine, who) = room();
    let (a, b) = (Position::primary(6, 2), Position::primary(6, 6));
    assert!(engine.order(who, PawnOrder::Move(a)));
    assert!(engine.order(who, PawnOrder::Move(b)));
    let mut passed = false;
    while busy(&engine, who) {
        engine.tick();
        passed |= at(&engine, who) == a;
    }
    assert!(passed);
    assert_eq!(at(&engine, who), b);
    assert_eq!(
        engine.ecs.get::<GraceWait>(who),
        Some(&GraceWait(GRACE_TICKS))
    );
    for _ in 0..GRACE_TICKS {
        assert!(engine.ecs.get::<GraceWait>(who).is_some());
        engine.tick();
    }
    assert!(engine.ecs.get::<GraceWait>(who).is_none());
}

#[test]
fn the_routine_waits_for_the_orders_and_the_grace() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let crew = engine
        .ecs
        .query::<(Entity, &crate::game::world::Routine)>()
        .iter(&engine.ecs)
        .map(|(e, _)| e)
        .min()
        .unwrap();
    let here = at(&engine, crew);
    engine.order(crew, PawnOrder::Move(here));
    for _ in 0..=GRACE_TICKS {
        engine.tick();
        assert_eq!(at(&engine, crew), here, "stays put");
    }
    let path = |engine: &GameEngine| engine.ecs.get::<Path>(crew).unwrap().0.len();
    assert_eq!(path(&engine), 0);
    engine.tick();
    assert!(path(&engine) > 0, "off to work again");
}

#[test]
fn building_takes_materials_and_is_done_from_beside() {
    let (mut engine, who) = room();
    let steel = 4;
    give(&mut engine, who, steel, 10);
    engine.order(who, build(Structure::Wall, 6, 4));
    finish(&mut engine, who);
    assert_eq!(tile(&engine, 6, 4), TileKind::Wall);
    assert!(held(&engine, who, steel) < 10);
    let (x, y) = at(&engine, who).xy();
    assert_eq!(x.abs_diff(6) + y.abs_diff(4), 1);
}

#[test]
fn without_materials_they_do_not_even_set_out() {
    let (mut engine, who) = room();
    engine.order(who, build(Structure::Wall, 6, 4));
    engine.order(who, PawnOrder::Move(Position::primary(2, 3)));
    finish(&mut engine, who);
    assert_eq!(at(&engine, who), Position::primary(2, 3), "the next order");
    assert_eq!(tile(&engine, 6, 4), TileKind::Floor);
}

#[test]
fn a_deconstruct_takes_one_layer() {
    let (mut engine, who) = room();
    engine
        .base_level_mut()
        .tile_map
        .set_tile(6, 4, TileKind::Wall)
        .unwrap();
    engine.order(who, PawnOrder::Deconstruct(Position::primary(6, 4)));
    finish(&mut engine, who);
    let left = tile(&engine, 6, 4);
    assert_ne!(left, TileKind::Wall);
    for _ in 0..60 {
        engine.tick();
    }
    assert_eq!(tile(&engine, 6, 4), left, "and leaves the rest");
}

#[test]
fn an_interrupted_site_is_taken_up_again() {
    let (mut engine, who) = room();
    give(&mut engine, who, 4, 10);
    engine.order(who, build(Structure::Wall, 3, 3));
    while engine.ecs.get::<WorkingOn>(who).is_none() {
        engine.tick();
    }
    let steel = held(&engine, who, 4);
    engine.order_now(who, PawnOrder::Move(Position::primary(7, 7)));
    assert!(engine.ecs.get::<WorkingOn>(who).is_none());
    finish(&mut engine, who);
    assert_eq!(tile(&engine, 3, 3), TileKind::Floor);
    engine.order(who, build(Structure::Wall, 3, 3));
    finish(&mut engine, who);
    assert_eq!(tile(&engine, 3, 3), TileKind::Wall);
    assert_eq!(held(&engine, who, 4), steel, "paid for once");
}

#[test]
fn a_repair_mends_and_whole_things_need_none() {
    use crate::game::repair::Repair;
    let (mut engine, who) = room();
    let wall = Position::primary(6, 4);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(6, 4, TileKind::Wall).unwrap();
    engine.order(who, PawnOrder::Repair(wall));
    engine.tick();
    assert!(!busy(&engine, who), "nothing to mend");
    let map = &mut engine.base_level_mut().tile_map;
    map.set_damage(6, 4, 20).unwrap();
    give(&mut engine, who, 4, 10);
    let needed = |engine: &GameEngine| Repair::needed_at(engine.defs(), engine.tile_map(), 6, 4);
    assert!(needed(&engine).is_some());
    engine.order(who, PawnOrder::Repair(wall));
    finish(&mut engine, who);
    assert_eq!(needed(&engine), None);
}

#[test]
fn an_item_is_fetched_and_put_down() {
    let (mut engine, who) = room();
    let from = Position::primary(5, 3);
    let item = crate::game::items::item_of_kind(2, 1);
    let item = engine.spawn_with_id((from, item));
    let id = engine.ecs.get::<PersistId>(item).unwrap().0;
    let to = Position::primary(2, 7);
    engine.order(who, PawnOrder::PickUp { item: id, from });
    engine.order(who, PawnOrder::Drop { item: id, at: to });
    finish(&mut engine, who);
    assert_eq!(engine.ecs.get::<Position>(item), Some(&to));
    // They no longer have it: dropped at once.
    engine.order(who, PawnOrder::Drop { item: id, at: from });
    engine.tick();
    assert!(!busy(&engine, who));
}

#[test]
fn storage_is_filled_and_taken_from() {
    let (mut engine, who) = room();
    let unit = Position::primary(6, 4);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(6, 4, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    give(&mut engine, who, 4, 3);
    let steel = carried_steel(&engine, who).unwrap();
    engine.order(
        who,
        PawnOrder::Drop {
            item: steel,
            at: unit,
        },
    );
    finish(&mut engine, who);
    assert_eq!(held(&engine, who, 4), 0);
    let lit = crate::game::lighting::LightMap::filled(10, 10, 15);
    engine.base_level_mut().light = lit;
    let seen = engine.order_tile(unit).unwrap();
    assert_eq!(seen.stored[0].items[0].id, steel, "in the unit");
    assert!(seen.items.is_empty(), "not on the floor");
    let order = PawnOrder::PickUp {
        item: steel,
        from: unit,
    };
    assert!(can_do(&engine.ecs, who, order));
    engine.order(who, order);
    finish(&mut engine, who);
    assert_eq!(held(&engine, who, 4), 3);
    assert!(!can_do(&engine.ecs, who, order), "it is gone from there");
}

fn carried_steel(engine: &GameEngine, who: Entity) -> Option<u64> {
    let row = engine.carried_list(who).into_iter().find(|r| r.count == 3);
    row.map(|r| r.id)
}

#[test]
fn the_closest_who_can_do_it_goes() {
    let (mut engine, near) = room();
    spawn_crew_at(&mut engine, 8, 8);
    let far = crew_entity_at(&mut engine, 8, 8).unwrap();
    let equipment = crate::game::equipment::Equipment::default();
    engine.ecs.entity_mut(far).insert(equipment);
    engine.tick();
    let both = [near, far];
    let wall = build(Structure::Wall, 3, 3);
    assert_eq!(engine.order_closest(&both, wall, false), None);
    give(&mut engine, far, 4, 10);
    assert_eq!(engine.order_closest(&both, wall, false), Some(far));
    // Queued after a job that may fetch the materials, it goes to them.
    engine.clear_orders(far);
    strip(&mut engine, far);
    assert_eq!(engine.order_closest(&both, wall, true), None);
    engine.order(near, PawnOrder::Move(Position::primary(2, 5)));
    assert_eq!(engine.order_closest(&both, wall, true), Some(near));
    assert_eq!(engine.ecs.get::<OrderQueue>(near).unwrap().orders.len(), 2);
    let here = PawnOrder::Move(Position::primary(2, 2));
    engine.order_closest(&[near], here, false);
    assert_eq!(engine.ecs.get::<OrderQueue>(near).unwrap().orders, [here]);
}

#[test]
fn a_group_spreads_out_inside_the_room() {
    let (mut engine, who) = room();
    spawn_crew_at(&mut engine, 3, 2);
    let other = crew_entity_at(&mut engine, 3, 2).unwrap();
    engine.tick();
    let to = Position::primary(6, 6);
    assert_eq!(engine.order_move(&[who, other], to, false), 2);
    finish(&mut engine, who);
    finish(&mut engine, other);
    assert_eq!(at(&engine, other), to, "the closest");
    let (x, y) = at(&engine, who).xy();
    assert_eq!(x.abs_diff(6) + y.abs_diff(6), 1);
    // Two tiles shut off by walls and a door: the third shares.
    let map = &mut engine.base_level_mut().tile_map;
    for (x, y) in [(2, 1), (2, 2), (1, 4)] {
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    map.set_tile(1, 3, TileKind::Door).unwrap();
    let (a, b) = (Position::primary(1, 1), Position::primary(1, 2));
    assert_eq!(spread(&engine.ecs, a, &[who, other, who]), [a, b, a]);
}

/// The test room with crew at (2, 2), (3, 2) and (4, 2).
fn three() -> (GameEngine, [Entity; 3]) {
    let (mut engine, first) = room();
    spawn_crew_at(&mut engine, 3, 2);
    spawn_crew_at(&mut engine, 4, 2);
    let others = [3, 4].map(|x| crew_entity_at(&mut engine, x, 2).unwrap());
    engine.tick();
    (engine, [first, others[0], others[1]])
}

fn last_order(engine: &GameEngine, who: Entity) -> Position {
    let queue = engine.ecs.get::<OrderQueue>(who).unwrap();
    queue.orders.back().unwrap().at()
}

#[test]
fn people_sent_to_one_tile_one_by_one_do_not_share_it() {
    let (mut engine, crew) = three();
    let to = Position::primary(6, 6);
    for who in crew {
        assert_eq!(engine.order_move(&[who], to, false), 1);
    }
    let ends = crew.map(|who| last_order(&engine, who));
    assert_eq!(ends[0], to, "the first has it");
    assert!(ends[1] != to && ends[2] != to && ends[1] != ends[2]);
    // Sent again, their own tile is free to them.
    engine.order_move(&[crew[0]], to, false);
    assert_eq!(last_order(&engine, crew[0]), to);
    for who in crew {
        finish(&mut engine, who);
    }
    assert_eq!(crew.map(|who| at(&engine, who)), ends);
}

#[test]
fn a_tile_someone_stands_on_is_taken_until_they_are_sent_off() {
    let (mut engine, [a, b, c]) = three();
    let here = at(&engine, a);
    engine.order_move(&[b], here, false);
    assert_ne!(last_order(&engine, b), here);
    let away = Position::primary(6, 6);
    engine.order_move(&[a], away, false);
    engine.order_move(&[c], here, false);
    assert_eq!(last_order(&engine, c), here, "they are leaving");
    // Moving as a group they make room for each other.
    engine.order_move(&[a, b, c], here, false);
    assert!([a, b, c]
        .iter()
        .any(|&who| last_order(&engine, who) == here));
}

#[test]
fn nowhere_to_go_is_dropped() {
    let (mut engine, who) = room();
    let here = at(&engine, who);
    let nowhere = Position::new(GridId(99), 1, 1, 0);
    for goal in [Position::primary(0, 0), nowhere] {
        engine.order(who, PawnOrder::Move(goal));
        engine.tick();
        assert!(!busy(&engine, who));
        assert_eq!(at(&engine, who), here);
    }
}

#[test]
fn orders_wait_while_possessed() {
    let (mut engine, who) = room();
    let goal = Position::primary(7, 2);
    engine.order(who, PawnOrder::Move(goal));
    engine.tick();
    engine.set_player(who);
    let here = at(&engine, who);
    for _ in 0..20 {
        engine.tick();
    }
    assert_eq!(at(&engine, who), here);
    engine.release_player();
    finish(&mut engine, who);
    assert_eq!(at(&engine, who), goal);
}

#[test]
fn the_starting_character_takes_orders_too() {
    let mut engine = engine_with_test_room();
    engine.tick();
    let who = engine.player().unwrap();
    assert!(engine.ecs.get::<Crew>(who).is_none());
    engine.release_player();
    engine.order(who, PawnOrder::Move(Position::primary(2, 5)));
    let mut ticks = 0;
    while at(&engine, who) != Position::primary(2, 5) {
        engine.tick();
        ticks += 1;
        assert!(ticks < 20);
    }
    assert_eq!(ticks, crew_walk(3), "at crew pace");
    // Possessed, held keys take them along at the same pace.
    finish(&mut engine, who);
    engine.set_player(who);
    let to = Position::primary(5, 5);
    let mut held_ticks = 0;
    while at(&engine, who) != to {
        engine.enqueue(PlayerCommand::Move(MoveIntent::right()));
        engine.tick();
        held_ticks += 1;
        assert!(held_ticks < 100);
    }
    assert!(
        held_ticks >= 3 * 2,
        "{held_ticks} ticks: crew pace, not a tile a tick"
    );
}

#[test]
fn the_dead_take_no_orders() {
    let (mut engine, who) = room();
    hurt(&mut engine, who);
    assert!(!engine.order(who, PawnOrder::Move(Position::primary(5, 5))));
    assert!(!busy(&engine, who));
}

#[test]
fn cleared_orders_do_nothing_more() {
    let (mut engine, who) = room();
    give(&mut engine, who, 4, 10);
    engine.order(who, build(Structure::Wall, 3, 2));
    while !engine.ecs.get::<OrderQueue>(who).unwrap().acted {
        engine.tick();
    }
    engine.clear_orders(who);
    engine.tick();
    assert_eq!(sites_at(&mut engine, 3, 2), 0, "the site was never placed");
    // Free again, they put the steel down: there is no stockpile for it.
    let down = crate::game::read::with::<crate::game::world::Item>(&engine.ecs)
        .find(|(e, i)| i.item_type_id == 4 && e.contains::<Position>())
        .map(|(_, i)| i.stack_count);
    assert_eq!(down, Some(10));
}

/// Saved at every tick of a job, it goes on just the same.
#[test]
fn a_game_saved_mid_order_goes_on_the_same() {
    let (mut engine, who) = room();
    plain_work(&mut engine);
    give(&mut engine, who, 4, 10);
    engine.order(who, build(Structure::Wall, 4, 2));
    engine.order(who, PawnOrder::Move(Position::primary(2, 6)));
    for _ in 0..70 {
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
        engine.tick();
        loaded.tick();
        assert_eq!(loaded.sim_state(), engine.sim_state());
    }
    assert!(!busy(&engine, who));
    assert_eq!(tile(&engine, 4, 2), TileKind::Wall);
}

#[test]
fn the_closest_is_the_shortest_walk_of_those_who_are_up() {
    let (mut engine, near) = room();
    spawn_crew_at(&mut engine, 2, 4);
    spawn_crew_at(&mut engine, 8, 8);
    let twin = crew_entity_at(&mut engine, 2, 4).unwrap();
    let far = crew_entity_at(&mut engine, 8, 8).unwrap();
    engine.tick();
    let pick = |engine: &GameEngine, who: &[Entity], x, y| {
        pick_closest_healthy(&engine.ecs, who, Position::primary(x, y))
    };
    let all = [far, twin, near];
    assert_eq!(pick(&engine, &all, 2, 3), Some(near), "a tie: lowest id");
    assert_eq!(pick(&engine, &all, 7, 8), Some(far));
    assert_eq!(pick(&engine, &all, 0, 4), Some(twin), "beside a wall");
    assert_eq!(pick(&engine, &[], 2, 3), None);
    // Wall `near` off from the target next door.
    let map = &mut engine.base_level_mut().tile_map;
    for (x, y) in [(3, 2), (2, 3), (1, 3), (3, 1)] {
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    assert_eq!(pick(&engine, &all, 4, 2), Some(twin));
    hurt(&mut engine, twin);
    assert_eq!(pick(&engine, &all, 4, 2), Some(far));
}

/// A crew member of the demo with a routine, possessed, facing a free floor
/// tile, which is returned.
fn possessed_crew() -> (GameEngine, Entity, Position) {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let crew: Vec<Entity> = engine
        .ecs
        .query::<(Entity, &crate::game::world::Routine)>()
        .iter(&engine.ecs)
        .map(|(e, _)| e)
        .collect();
    for who in crew {
        let here = at(&engine, who);
        for heading in Heading::ALL {
            let (x, y) = here.faced(heading).unwrap();
            let beside = here.with_xy(x, y);
            let free = !crate::game::systems::person_at(&mut engine.ecs, beside);
            if free && tile(&engine, x, y) == TileKind::Floor {
                engine.set_player(who);
                engine.ecs.entity_mut(who).insert(heading);
                return (engine, who, beside);
            }
        }
    }
    panic!("nobody has a free floor tile beside them");
}

fn start_table(engine: &mut GameEngine, who: Entity, site: Position) {
    let table = crate::game::construction::ConstructionSite {
        action: SiteAction::Build(Structure::Table),
        progress: 0,
    };
    engine.spawn_with_id((site, table));
    engine.ecs.entity_mut(who).insert(WorkingOn(site));
}

/// They wait out the moment after it where they stand, then their routine
/// takes them away.
fn waits_then_leaves(engine: &mut GameEngine, who: Entity) {
    let here = at(engine, who);
    for _ in 1..GRACE_TICKS {
        engine.tick();
        assert_eq!(at(engine, who), here, "waits a moment");
    }
    for _ in 0..300 {
        engine.tick();
        if at(engine, who) != here {
            return;
        }
    }
    panic!("never went back to the routine");
}

#[test]
fn let_go_mid_build_they_finish_it_at_their_own_pace() {
    let (mut engine, who, site) = possessed_crew();
    plain_work(&mut engine);
    let here = at(&engine, who);
    start_table(&mut engine, who, site);
    for _ in 0..10 {
        engine.tick();
    }
    assert_eq!(
        site_progress(&mut engine, site.x, site.y),
        Some(20 * WORK_PER_TICK)
    );
    engine.release_player();
    for done in 21..40 {
        engine.tick();
        assert_eq!(
            site_progress(&mut engine, site.x, site.y),
            Some(done * WORK_PER_TICK)
        );
        assert_eq!(at(&engine, who), here, "stays at it");
    }
    engine.tick();
    assert_eq!(tile(&engine, site.x, site.y), TileKind::Table);
    assert!(engine.ecs.get::<WorkingOn>(who).is_none());
    waits_then_leaves(&mut engine, who);
}

#[test]
fn let_go_mid_treatment_they_finish_it() {
    use crate::game::medical::{BodyPart, Treating};
    let (mut engine, who, _) = possessed_crew();
    let here = at(&engine, who);
    give(&mut engine, who, 4, 3);
    let treating = Treating {
        item: carried_steel(&engine, who).unwrap(),
        patient: engine
            .ecs
            .get::<crate::game::world::PersistId>(who)
            .unwrap()
            .0,
        part: BodyPart::Head,
        left: 20,
        total: 20,
        at: here,
        patient_at: here,
    };
    engine.ecs.entity_mut(who).insert(treating);
    engine.release_player();
    for left in (1..20).rev() {
        engine.tick();
        assert_eq!(engine.ecs.get::<Treating>(who).unwrap().left, left);
    }
    engine.tick();
    assert!(engine.ecs.get::<Treating>(who).is_none());
    waits_then_leaves(&mut engine, who);
}

#[test]
fn an_order_breaks_off_what_they_were_left_doing_or_waits_for_it() {
    for now in [true, false] {
        let (mut engine, who, site) = possessed_crew();
        let here = at(&engine, who);
        start_table(&mut engine, who, site);
        engine.tick();
        engine.release_player();
        let order = PawnOrder::Move(here);
        let given = if now {
            engine.order_now(who, order)
        } else {
            engine.order(who, order)
        };
        assert!(given);
        finish(&mut engine, who);
        let built = tile(&engine, site.x, site.y) == TileKind::Table;
        assert_eq!(built, !now);
    }
}

#[test]
fn work_they_turned_away_from_does_not_hold_them() {
    let (mut engine, who, site) = possessed_crew();
    start_table(&mut engine, who, site);
    let heading = *engine.ecs.get::<Heading>(who).unwrap();
    engine.ecs.entity_mut(who).insert(heading.opposite());
    engine.release_player();
    engine.tick();
    assert!(engine.ecs.get::<WorkingOn>(who).is_none());
}

/// How many ticks a crew member of the test room takes to walk `tiles`
/// tiles in a straight line on an order.
fn crew_walk(tiles: u16) -> usize {
    let (mut engine, who) = room();
    let to = Position::primary(2, 2 + tiles);
    engine.order(who, PawnOrder::Move(to));
    let mut ticks = 0;
    while at(&engine, who) != to {
        engine.tick();
        ticks += 1;
        assert!(ticks < 100);
    }
    ticks
}

#[test]
fn the_demo_starter_is_let_go_like_any_crew_member() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let who = engine.player().unwrap();
    engine.release_player();
    assert_eq!(
        engine.ecs.get::<crate::game::world::MoveSpeed>(who),
        Some(&crate::game::world::MoveSpeed::CREW)
    );
    assert_eq!(crate::game::names::role_name(&engine.ecs, who), "Engineer");
    assert!(engine.ecs.get::<crate::game::world::Routine>(who).is_none());
    let here = at(&engine, who);
    let to = here.with_xy(here.x + 3, here.y);
    engine.order(who, PawnOrder::Move(to));
    let mut ticks = 0;
    while at(&engine, who) != to {
        engine.tick();
        ticks += 1;
        assert!(ticks < 100);
    }
    assert_eq!(ticks, crew_walk(3));
}

#[test]
fn commands_an_order_gave_do_not_act_for_the_player() {
    let (mut engine, who) = room();
    give(&mut engine, who, 4, 10);
    engine.order(who, build(Structure::Wall, 3, 2));
    engine.tick();
    assert!(
        engine.ecs.get::<OrderQueue>(who).unwrap().acted,
        "commands given"
    );
    engine.set_player(who);
    engine.tick();
    assert_eq!(
        sites_at(&mut engine, 3, 2),
        0,
        "not placed under the player"
    );
    assert!(busy(&engine, who), "the order waits");
    engine.release_player();
    finish(&mut engine, who);
    assert_eq!(tile(&engine, 3, 2), TileKind::Wall, "done after all");
}

#[test]
fn a_site_is_cancelled_from_beside_it_and_its_cost_comes_back() {
    let (mut engine, who) = room();
    let spot = Position::primary(6, 4);
    let site = crate::game::construction::ConstructionSite {
        action: SiteAction::Build(Structure::Wall),
        progress: 5,
    };
    engine.spawn_with_id((spot, site));
    assert!(engine.order(who, PawnOrder::CancelSite(spot)));
    finish(&mut engine, who);
    assert_eq!(sites_at(&mut engine, 6, 4), 0);
    assert_eq!(tile(&engine, 6, 4), TileKind::Floor);
    assert!(held(&engine, who, 4) > 0, "the wall's steel comes back");
    // Nothing left to cancel: the order is dropped.
    engine.order(who, PawnOrder::CancelSite(spot));
    engine.order(who, PawnOrder::Move(Position::primary(2, 3)));
    finish(&mut engine, who);
    assert_eq!(at(&engine, who), Position::primary(2, 3));
}
