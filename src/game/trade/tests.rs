use std::collections::BTreeMap;

use super::*;
use crate::game::world::{Item, Position};
use crate::game::GameEngine;

/// The demo, with a trader docked who has 20 steel sheets and 300 credits.
fn docked() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    engine.debug_trader();
    until(&mut engine, 2000, |e| e.trader_docked());
    let mut trade = engine.ecs.resource_mut::<Trade>();
    let trader = trade.here.as_mut().unwrap();
    trader.goods = vec![Good {
        ware: 4.into(),
        count: 20,
    }];
    trader.credits = 300;
    engine
}

fn until(engine: &mut GameEngine, most: u32, there: impl Fn(&GameEngine) -> bool) {
    for _ in 0..most {
        if there(engine) {
            return;
        }
        engine.tick();
    }
    panic!("not within {most} ticks: {:?}", trader(&engine.ecs));
}

fn row(engine: &GameEngine, item: u16) -> TradeRow {
    let view = engine.trade_view().unwrap();
    view.rows
        .into_iter()
        .find(|r| r.ware == item.into())
        .unwrap()
}

#[test]
fn a_trader_docks_stays_and_is_gone_with_its_ship() {
    let mut engine = docked();
    let ship = trader(&engine.ecs).unwrap().ship;
    assert!(engine.grids().docks.parent_link(ship).is_some());
    let stay = u32::from(engine.defs().trade.stay_ticks);
    until(&mut engine, stay + 2000, |e| trader(&e.ecs).is_none());
    assert!(engine.grids().get(ship).is_none());
    let next = engine.ecs.resource::<Trade>().next;
    let (least, most) = engine.defs().trade.every_ticks;
    assert!((least..=most).contains(&next));
    assert!(engine.trade_view().is_none());
}

#[test]
fn one_comes_by_itself_and_again_later_when_it_can_not_now() {
    let mut engine = GameEngine::new_demo_scene();
    engine.ecs.resource_mut::<Trade>().next = 3;
    until(&mut engine, 10, |e| trader(&e.ecs).is_some());
    // A place nobody can dock at.
    let mut engine = GameEngine::new_with_test_room();
    engine.ecs.resource_mut::<Trade>().next = 0;
    engine.tick();
    let trade = engine.ecs.resource::<Trade>();
    assert_eq!((trade.next, &trade.here), (AGAIN_TICKS, &None));
}

#[test]
fn goods_and_credits_go_in_one_deal() {
    let mut engine = docked();
    // Machine parts sold, steel bought.
    let (steel, parts) = (row(&engine, 4), row(&engine, 6));
    assert!(parts.ours >= 3, "the demo has some in its stockpiles");
    let credits = engine.trade_view().unwrap().ours;
    let deal = BTreeMap::from([(4.into(), 10), (6.into(), -3)]);
    engine.trade(&deal).unwrap();
    let view = engine.trade_view().unwrap();
    let balance = 3 * i64::from(parts.pays) - 10 * i64::from(steel.asks);
    assert_eq!(i64::from(view.ours), i64::from(credits) + balance);
    assert_eq!(i64::from(view.theirs), 300 - balance);
    assert_eq!(row(&engine, 6).ours, parts.ours - 3);
    assert_eq!((row(&engine, 4).theirs, row(&engine, 6).theirs), (10, 3));
    // The steel lies inside the airlock.
    let inside = entry::inner(&trader(&engine.ecs).unwrap().link.parent);
    let lying = crate::game::read::with::<Item>(&engine.ecs)
        .filter(|(e, i)| i.item_type_id == 4 && e.get::<Position>() == Some(&inside))
        .map(|(_, i)| i.stack_count)
        .sum::<u16>();
    assert_eq!(lying, 10);
}

#[test]
fn no_deal_leaves_everything_as_it_was() {
    let mut engine = docked();
    let before = engine.canonical_hash();
    for bad in [
        BTreeMap::from([(4.into(), 21)]),
        BTreeMap::from([(4.into(), -60_000)]),
        BTreeMap::from([(110.into(), 1)]),
        BTreeMap::new(),
    ] {
        assert!(engine.trade(&bad).is_err(), "{bad:?}");
    }
    engine.ecs.resource_mut::<Trade>().credits = 0;
    assert_eq!(
        engine.trade(&BTreeMap::from([(4.into(), 1)])),
        Err("You can't pay for that")
    );
    engine.ecs.resource_mut::<Trade>().credits = engine.defs().trade.start_credits;
    assert_eq!(engine.canonical_hash(), before);
}

#[test]
fn a_visit_goes_on_the_same_after_a_load() {
    let mut engine = docked();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..30 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn each_grade_is_a_ware_of_its_own_and_a_better_one_costs_more() {
    use crate::game::crafting::grade::graded;
    let mut engine = docked();
    let of = |e: &mut GameEngine, grade| Ware {
        item: 148,
        variant: graded(&mut e.ecs, 148, grade),
    };
    let (poor, fine) = (of(&mut engine, 2), of(&mut engine, 9));
    let mut trade = engine.ecs.resource_mut::<Trade>();
    trade.credits = 5000;
    let goods = &mut trade.here.as_mut().unwrap().goods;
    *goods = [fine, poor].map(|ware| Good { ware, count: 5 }).into();
    goods.sort_by_key(|g| g.ware);
    let rows = engine.trade_view().unwrap().rows;
    let at = |ware| rows.iter().position(|r| r.ware == ware).unwrap();
    assert!(at(poor) < at(fine));
    assert!(rows[at(poor)].asks < rows[at(fine)].asks);
    assert_eq!(rows[at(fine)].name, "Refined Copper 9");
    engine.trade(&BTreeMap::from([(fine, 5)])).unwrap();
    let inside = entry::inner(&trader(&engine.ecs).unwrap().link.parent);
    let bought = crate::game::read::with::<Item>(&engine.ecs)
        .any(|(e, i)| i.variant == fine.variant && e.get::<Position>() == Some(&inside));
    assert!(bought && fine.variant.is_some());
    assert!(GameEngine::from_sim_state(&engine.sim_state()).is_ok());
}
