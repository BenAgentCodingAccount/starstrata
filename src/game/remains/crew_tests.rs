//! Tests of crew seeing to the dead, by themselves and on orders, and of
//! what the dead have on them as the last resort.

use super::flung::Flung;
use super::holder::{holder, Kind};
use super::tests::{at, body, give, id, raider, room, AT, FRONT};
use super::*;
use crate::game::ai::raiders::spawn_raider;
use crate::game::equipment::EquipSlot;
use crate::game::grid::GridOwner;
use crate::game::heading::Heading;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::pawn_orders::PawnOrder;
use crate::game::pull::{self, Pulling};
use crate::game::spacewalk::tests::suit_up;
use crate::game::test_room::Crew;
use crate::game::view::AlertKind;
use crate::game::world::{Item, TileKind};
use crate::game::GameEngine;

/// One of the crew at `(x, y)`.
fn hand(engine: &mut GameEngine, (x, y): (u16, u16)) -> Entity {
    let who = spawn_raider(&mut engine.ecs, at((x, y)), GridOwner::Player);
    engine.ecs.entity_mut(who).insert(Crew);
    who
}

/// One of the crew's own, dead at `place`.
fn own(engine: &mut GameEngine, place: (u16, u16)) -> Entity {
    let who = hand(engine, place);
    engine.ecs.get_mut::<Body>(who).unwrap().dead = true;
    who
}

fn until(engine: &mut GameEngine, ticks: u32, done: impl Fn(&GameEngine) -> bool) -> bool {
    (0..ticks).any(|_| {
        engine.tick();
        done(engine)
    })
}

fn place(engine: &GameEngine, who: Entity) -> Option<(u16, u16)> {
    engine.ecs.get::<Position>(who).map(|p| p.xy())
}

fn in_drawer(engine: &GameEngine, who: Entity) -> bool {
    let kept = holder(&engine.ecs, Kind::Drawers, at(AT));
    kept.slots.iter().any(|s| s.body == Some(id(engine, who)))
}

fn wears(engine: &GameEngine, who: Entity) -> Vec<EquipSlot> {
    let worn = engine.ecs.get::<Equipment>(who).unwrap();
    worn.filled().map(|(slot, _)| slot).collect()
}

fn loose(engine: &GameEngine) -> usize {
    read::with_both::<Item, Position>(&engine.ecs).count()
}

/// The room with a morgue tray, the possessed out of the way in a corner.
fn morgue() -> GameEngine {
    room(TileKind::MorgueDrawers, (10, 10)).0
}

#[test]
fn the_crews_own_are_prepared_on_the_slab_and_laid_in_a_drawer() {
    let mut engine = morgue();
    let slab = (8, 6);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(slab.0, slab.1, TileKind::MorgueSlab).unwrap();
    hand(&mut engine, (2, 8));
    let dead = own(&mut engine, (4, 9));
    assert!(wears(&engine, dead).len() > 2);
    let on_slab = |e: &GameEngine| place(e, dead) == Some(slab);
    assert!(until(&mut engine, 300, on_slab));
    let laid = |e: &GameEngine| in_drawer(e, dead);
    assert!(until(&mut engine, 800, laid), "{:?}", place(&engine, dead));
    let kept = &engine.defs().bodies.kept;
    assert!(wears(&engine, dead).iter().all(|slot| kept.contains(slot)));
    assert!(loose(&engine) > 0, "their things are left for the next");
    let held = read::with::<Pulling>(&engine.ecs).count();
    assert_eq!(held, 0);
}

#[test]
fn others_lie_where_they_are_until_ordered_and_are_stripped_of_everything() {
    let mut engine = morgue();
    let who = hand(&mut engine, (2, 8));
    let dead = body(&mut engine, (4, 9));
    assert!(!until(&mut engine, 60, |e| place(e, dead) != Some((4, 9))));
    let body = id(&engine, dead);
    let went = engine.order_bodies(&[who], &[body], Deed::Morgue, false);
    assert_eq!(went, [who]);
    assert!(until(&mut engine, 1500, |e| in_drawer(e, dead)));
    assert_eq!(wears(&engine, dead), []);
}

#[test]
fn nobody_sees_to_the_dead_with_an_enemy_about() {
    let mut engine = morgue();
    hand(&mut engine, (2, 8));
    let dead = own(&mut engine, (4, 9));
    // Without a gun, so nobody is shot meanwhile.
    let foe = raider(&mut engine, (9, 2));
    crate::game::test_support::strip(&mut engine, foe);
    let sent = |e: &GameEngine| {
        let mut jobs = read::with::<JobAssignment>(&e.ecs);
        jobs.any(|(_, a)| matches!(a.job, JobKind::Body { .. }))
    };
    let world = &engine.ecs;
    assert!(!crate::game::jobs::sees_to_the_dead(world, engine.grids()));
    engine.ecs.get_mut::<Body>(foe).unwrap().dead = true;
    assert!(until(&mut engine, 30, sent));
    let _ = dead;
}

#[test]
fn with_no_drawer_free_they_lie_beside_the_tray_and_an_alert_says_so() {
    let mut engine = morgue();
    engine.release_player();
    hand(&mut engine, (2, 8));
    let all: Vec<Entity> = (0..4).map(|i| own(&mut engine, (3 + i, 9))).collect();
    let kept = |e: &GameEngine| all.iter().filter(|&&b| in_drawer(e, b)).count();
    assert!(
        until(&mut engine, 6000, |e| kept(e) == 3),
        "{}",
        kept(&engine)
    );
    for _ in 0..600 {
        engine.tick();
    }
    let left = all.iter().copied().find(|&b| !in_drawer(&engine, b));
    let lies = place(&engine, left.unwrap()).unwrap();
    assert_ne!(lies, FRONT, "the way to the drawers is free");
    let full = |a: &crate::game::view::Alert| a.kind == AlertKind::MorgueFull;
    assert_eq!(engine.alerts().into_iter().filter(full).count(), 1);
}

#[test]
fn without_a_tray_their_own_stay_and_the_alert_tells_of_it() {
    let (mut engine, _) = room(TileKind::Incinerator, (10, 10));
    hand(&mut engine, (2, 8));
    let dead = own(&mut engine, (4, 9));
    assert!(!until(&mut engine, 100, |e| place(e, dead) != Some((4, 9))));
    let told = engine.alerts();
    assert!(told.iter().any(|a| a.kind == AlertKind::MorgueFull));
}

#[test]
fn every_dead_enemy_is_stripped_and_burnt_when_told_so_from_afar() {
    let (mut engine, _) = room(TileKind::Incinerator, (10, 10));
    hand(&mut engine, (2, 8));
    let dead = [body(&mut engine, (4, 9)), body(&mut engine, (7, 9))];
    let mine = own(&mut engine, (9, 9));
    assert_eq!(engine.burn_strangers(true), 2);
    let gone = |e: &GameEngine| dead.iter().all(|&d| e.ecs.get_entity(d).is_none());
    assert!(until(&mut engine, 4000, gone));
    assert!(
        engine.ecs.get_entity(mine).is_some(),
        "never the crew's own"
    );
    assert!(loose(&engine) > 4, "what they had is not burnt");
}

#[test]
fn a_body_goes_out_of_the_chute_as_it_is() {
    let mut engine = morgue();
    let who = hand(&mut engine, (2, 8));
    let dead = body(&mut engine, (4, 9));
    let (body, deed) = (id(&engine, dead), Deed::Space { strip: false });
    assert_eq!(engine.order_bodies(&[who], &[body], deed, false), [who]);
    let flies = |e: &GameEngine| e.ecs.get::<Flung>(dead).is_some();
    assert!(until(&mut engine, 600, flies));
    assert!(!wears(&engine, dead).is_empty());
}

/// The room without its chute, and a hole in the wall there.
fn holed() -> GameEngine {
    let mut engine = morgue();
    let map = &mut engine.base_level_mut().tile_map;
    for (x, y) in [super::tests::CHUTE, AT] {
        map.set_tile(x, y, TileKind::Floor).unwrap();
    }
    map.set_tile(0, 6, TileKind::Space).unwrap();
    engine
}

#[test]
fn with_no_chute_someone_in_a_suit_throws_it_out_by_hand() {
    let mut engine = holed();
    let who = hand(&mut engine, (2, 8));
    let dead = body(&mut engine, (4, 9));
    let (body, deed) = (id(&engine, dead), Deed::Space { strip: false });
    let went = engine.order_bodies(&[who], &[body], deed, false);
    assert_eq!(went, [], "not without a suit");
    assert_eq!(remains(&engine.ecs, dead).fate, Some(deed), "it waits");
    suit_up(&mut engine, who);
    assert_eq!(engine.order_bodies(&[who], &[body], deed, false), [who]);
    let flies = |e: &GameEngine| e.ecs.get::<Flung>(dead).is_some();
    assert!(until(&mut engine, 600, flies), "{:?}", place(&engine, dead));
}

#[test]
fn the_possessed_throws_out_what_lies_beside_them() {
    let mut engine = holed();
    let me = engine.player().unwrap();
    let dead = body(&mut engine, (2, 6));
    let target = id(&engine, dead);
    assert_eq!(engine.throw_out(target), None, "no space beside them");
    engine.ecs.entity_mut(me).insert(at((1, 6)));
    let command = engine.throw_out(target).unwrap();
    engine.enqueue(command);
    engine.tick();
    assert!(engine.ecs.get::<Flung>(dead).is_some());
}

#[test]
fn a_body_is_moved_and_stripped_on_orders() {
    let mut engine = morgue();
    let who = hand(&mut engine, (2, 8));
    let dead = body(&mut engine, (4, 9));
    let body = id(&engine, dead);
    let to = Deed::Move(at((9, 3)));
    assert_eq!(engine.order_bodies(&[who], &[body], to, false), [who]);
    assert!(until(&mut engine, 400, |e| place(e, dead) == Some((9, 3))));
    assert!(!wears(&engine, dead).is_empty());
    engine.order_bodies(&[who], &[body], Deed::Strip, true);
    assert!(until(&mut engine, 400, |e| wears(e, dead).is_empty()));
    assert_eq!(place(&engine, dead), Some((9, 3)));
    assert_eq!(remains(&engine.ecs, dead).fate, None);
}

#[test]
fn taking_back_the_order_lets_go_of_the_body() {
    let mut engine = morgue();
    let who = hand(&mut engine, (2, 8));
    let dead = body(&mut engine, (4, 9));
    let body = id(&engine, dead);
    engine.order_bodies(&[who], &[body], Deed::Move(at((9, 3))), false);
    let pulls = |e: &GameEngine| e.ecs.get::<Pulling>(who).is_some();
    assert!(until(&mut engine, 200, pulls));
    engine.clear_orders(who);
    assert!(!pulls(&engine));
}

#[test]
fn a_drawer_the_player_slid_out_is_let_be() {
    let (mut engine, _) = room(TileKind::MorgueDrawers, (5, 5));
    let dead = own(&mut engine, FRONT);
    give(&mut engine, AT, super::holder::HolderAct::Open(0));
    give(&mut engine, AT, super::holder::HolderAct::Shut);
    assert!(in_drawer(&engine, dead));
    give(&mut engine, AT, super::holder::HolderAct::Open(0));
    hand(&mut engine, (8, 8));
    assert!(!until(&mut engine, 60, |e| place(e, dead) != Some(FRONT)));
}

#[test]
fn what_is_nowhere_else_is_taken_off_the_dead_others_first() {
    let mut engine = morgue();
    engine.release_player();
    let who = hand(&mut engine, (2, 8));
    let steel = 1;
    let stock = |engine: &mut GameEngine, who: Entity| {
        let item = engine.defs().new_item(steel, 5);
        let item = engine.spawn_with_id(item);
        let mut worn = engine.ecs.get_mut::<Equipment>(who).unwrap();
        worn.set(EquipSlot::RightHand, Some(item));
        item
    };
    let foe = body(&mut engine, (8, 9));
    let theirs = stock(&mut engine, foe);
    let world = &engine.ecs;
    let is = |e: Entity| {
        world
            .get::<Item>(e)
            .is_some_and(|i| i.item_type_id == steel)
    };
    let job = crate::game::jobs::on_bodies(world, engine.grids(), is);
    let it = id(&engine, theirs);
    let taken = matches!(job, Some(JobKind::TakeOff { item, .. }) if item == it);
    assert!(taken, "{job:?}");
    engine
        .ecs
        .entity_mut(who)
        .insert(JobAssignment::new(job.unwrap()));
    let lies = |e: &GameEngine| {
        e.ecs.get::<Position>(theirs).is_some() && e.ecs.get::<JobAssignment>(who).is_none()
    };
    assert!(until(&mut engine, 300, lies));
}

/// A dead enemy at `at` with one of the item `kind` in hand.
fn body_with(engine: &mut GameEngine, at: (u16, u16), kind: u16) -> Entity {
    let foe = body(engine, at);
    let item = engine.defs().new_item(kind, 1);
    let item = engine.spawn_with_id(item);
    let mut worn = engine.ecs.get_mut::<Equipment>(foe).unwrap();
    worn.set(EquipSlot::RightHand, Some(item));
    foe
}

#[test]
fn the_starving_and_the_hurt_go_through_the_pockets_of_the_dead() {
    const RATION: u16 = 2;
    const GAUZE: u16 = 53;
    let mut engine = morgue();
    engine.release_player();
    let who = hand(&mut engine, (2, 8));
    crate::game::test_support::strip(&mut engine, who);
    body_with(&mut engine, (8, 9), RATION);
    body_with(&mut engine, (8, 2), GAUZE);
    let starving = engine.defs().medical.hunger.starving;
    engine.ecs.get_mut::<Body>(who).unwrap().hunger = starving + 10;
    let hunger = |e: &GameEngine| e.ecs.get::<Body>(who).unwrap().hunger;
    assert!(until(&mut engine, 800, |e| hunger(e) < starving));
    let arm = crate::game::medical::BodyPart::LeftArm.index();
    engine.ecs.get_mut::<Body>(who).unwrap().bleeding[arm] = 50;
    let well = |e: &GameEngine| !e.ecs.get::<Body>(who).unwrap().is_bleeding();
    assert!(until(&mut engine, 800, well));
}

#[test]
fn a_pulled_body_comes_along_up_the_stairs() {
    let mut engine = GameEngine::new_demo_scene();
    let (sx, sy) = crate::game::demo_levels::STAIRWELL;
    let on = |z| Position::new(crate::game::grid::GridId::PRIMARY, sx, sy, z);
    let (stairs, up, foot) = {
        let grid = engine.grids().primary();
        let uphill = |at| crate::game::vertical::stairs_uphill(grid, at);
        let mut levels = [-1, 0].into_iter().map(on);
        let stairs = levels.find(|&at| uphill(at).is_some()).unwrap();
        let way = uphill(stairs).unwrap();
        let up = crate::game::vertical::stairs_up(grid, engine.defs(), stairs).unwrap();
        let (x, y) = stairs.faced(way.opposite()).unwrap();
        (stairs, up, stairs.with_xy(x, y))
    };
    let who = spawn_raider(&mut engine.ecs, stairs, GridOwner::Player);
    let dead = spawn_raider(&mut engine.ecs, foot, GridOwner::Player);
    engine.ecs.get_mut::<Body>(dead).unwrap().dead = true;
    let target = id(&engine, dead);
    assert!(pull::set(&mut engine.ecs, who, Some(target)));
    engine.ecs.entity_mut(who).insert(up);
    let grids = std::mem::take(engine.grids_mut());
    pull::follow(&mut engine.ecs, &grids, who, stairs);
    let next = up.with_xy(up.x, up.y);
    let (x, y) = next.faced(Heading::N).unwrap();
    engine.ecs.entity_mut(who).insert(next.with_xy(x, y));
    pull::follow(&mut engine.ecs, &grids, who, up);
    *engine.grids_mut() = grids;
    assert_eq!(engine.ecs.get::<Position>(dead), Some(&up));
    assert!(engine.ecs.get::<Pulling>(who).is_some());
}

#[test]
fn an_order_for_a_body_that_is_gone_is_over() {
    let mut engine = morgue();
    let who = hand(&mut engine, (2, 8));
    let order = PawnOrder::Body {
        body: u64::MAX,
        deed: Deed::Strip,
        at: at((4, 9)),
    };
    assert!(engine.order(who, order));
    let over = |e: &GameEngine| {
        let queue = e.ecs.get::<crate::game::pawn_orders::OrderQueue>(who);
        queue.is_none()
    };
    assert!(until(&mut engine, 5, over));
}
