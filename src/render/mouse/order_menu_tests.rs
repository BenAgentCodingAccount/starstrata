use super::*;
use crate::game::lighting::LightMap;
use crate::game::test_support::*;
use crate::game::world::TileKind;

/// The test room, lit, with a crew member at (2, 2) and nobody possessed.
fn room() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    spawn_crew_at(&mut engine, 2, 2);
    let who = crew_entity_at(&mut engine, 2, 2).unwrap();
    let equipment = crate::game::equipment::Equipment::default();
    engine.ecs.entity_mut(who).insert(equipment);
    engine.release_player();
    engine.tick();
    engine.base_level_mut().light = LightMap::filled(10, 10, 15);
    (engine, who)
}

fn open(engine: &GameEngine, who: Entity, x: u16, y: u16) -> OrderMenu {
    let at = Position::primary(x, y);
    OrderMenu::open(engine, &[who], at, (0, 0), Some((x, y))).unwrap()
}

fn labels(menu: &OrderMenu) -> Vec<&str> {
    menu.rows().iter().map(|r| r.label.as_str()).collect()
}

/// Choose the row labelled `label`.
fn choose(menu: &mut OrderMenu, label: &str) -> OrderEffect {
    let i = labels(menu).iter().position(|l| *l == label);
    menu.choose(i.unwrap_or_else(|| panic!("no {label} in {:?}", labels(menu))))
}

#[test]
fn a_floor_offers_moving_building_and_looking() {
    let (engine, who) = room();
    let mut menu = open(&engine, who, 5, 4);
    assert_eq!(menu.rows()[0].choice, OrderChoice::MoveHere);
    assert_eq!(labels(&menu).last(), Some(&"Detailed look"));
    assert!(!labels(&menu).iter().any(|l| l.starts_with("Put down")));
    assert_eq!(choose(&mut menu, "Build..."), OrderEffect::None);
    let wall = menu.rows().iter().find(|r| r.label.starts_with("Wall"));
    let wall = wall.unwrap();
    assert!(!wall.able && wall.label.contains("(needs "), "{wall:?}");
    // Esc goes back first, then closes.
    assert_eq!(menu.handle(StarstrataInput::Back), OrderEffect::None);
    assert_eq!(menu.rows()[0].choice, OrderChoice::MoveHere);
    assert_eq!(menu.handle(StarstrataInput::Back), OrderEffect::Close);
}

#[test]
fn materials_make_a_build_able() {
    let (mut engine, who) = room();
    give(&mut engine, who, 4, 10);
    let mut menu = open(&engine, who, 5, 4);
    choose(&mut menu, "Build...");
    let wall = menu.rows().iter().find(|r| r.label.starts_with("Wall"));
    assert!(wall.unwrap().able);
    menu.handle(StarstrataInput::Back);
    choose(&mut menu, "Put down...");
    assert!(menu.rows()[0].label.ends_with(" x10"), "{:?}", menu.rows());
    assert!(matches!(
        menu.choose(0),
        OrderEffect::Choose(OrderRow {
            choice: OrderChoice::Order(PawnOrder::Drop { .. }),
            ..
        })
    ));
}

#[test]
fn a_wall_can_be_mended_and_taken_down_but_not_stood_on() {
    let (mut engine, who) = room();
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(5, 4, TileKind::Wall).unwrap();
    map.set_damage(5, 4, 20).unwrap();
    let menu = open(&engine, who, 5, 4);
    let at = Position::primary(5, 4);
    let has = |order| {
        let wanted = OrderChoice::Order(order);
        menu.rows().iter().any(|r| r.choice == wanted)
    };
    assert!(has(PawnOrder::Repair(at)) && has(PawnOrder::Deconstruct(at)));
    let moves = |m: &OrderMenu| m.rows().iter().any(|r| r.choice == OrderChoice::MoveHere);
    assert!(!moves(&menu));
}

#[test]
fn items_on_the_floor_and_in_a_unit_are_offered() {
    let (mut engine, who) = room();
    let item = || crate::game::items::item_of_kind(2, 1);
    engine.spawn_with_id((Position::primary(5, 4), item()));
    let menu = open(&engine, who, 5, 4);
    let label = labels(&menu)
        .into_iter()
        .find(|l| l.starts_with("Pick up "));
    let name = label.unwrap().trim_start_matches("Pick up ").to_string();

    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(5, 4, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    let at = Position::primary(5, 4);
    let unit = crate::game::storage::unit_at(&engine.ecs, at).unwrap();
    let inside = engine.ecs.spawn((item(), PersistId(9000))).id();
    let contents = crate::game::equipment::Contents(vec![inside]);
    engine.ecs.entity_mut(unit).insert(contents);
    let mut menu = open(&engine, who, 5, 4);
    choose(&mut menu, "Take from storage...");
    assert_eq!(labels(&menu), [name.as_str()]);
    assert!(menu.rows()[0].able);
}

#[test]
fn a_site_is_finished_or_cancelled() {
    use crate::game::construction::{ConstructionSite, Structure};
    let (mut engine, who) = room();
    let action = SiteAction::Build(Structure::Wall);
    let site = ConstructionSite {
        action,
        progress: 3,
    };
    let at = Position::primary(5, 4);
    engine.spawn_with_id((at, site));
    let menu = open(&engine, who, 5, 4);
    let row = &menu.rows()[1];
    assert_eq!(row.label, "Finish: Wall");
    assert!(row.able, "its materials are paid");
    let cancel = &menu.rows()[2];
    assert_eq!(cancel.label, "Cancel: Wall");
    assert_eq!(cancel.choice, OrderChoice::Order(PawnOrder::CancelSite(at)));
    assert!(cancel.able);
    assert!(!labels(&menu).contains(&"Build..."));
}

#[test]
fn cancel_orders_shows_while_anyone_selected_has_orders() {
    let (mut engine, who) = room();
    assert!(!labels(&open(&engine, who, 5, 4)).contains(&"Cancel orders"));
    engine.order(who, PawnOrder::Move(Position::primary(6, 6)));
    let mut menu = open(&engine, who, 5, 4);
    assert!(matches!(
        choose(&mut menu, "Cancel orders"),
        OrderEffect::Choose(OrderRow {
            choice: OrderChoice::CancelOrders,
            ..
        })
    ));
}

#[test]
fn with_no_way_there_everything_but_looking_is_grey() {
    let (mut engine, who) = room();
    let map = &mut engine.base_level_mut().tile_map;
    for (x, y) in [(3, 2), (2, 3), (1, 3), (3, 1)] {
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    let menu = open(&engine, who, 6, 6);
    let able: Vec<_> = menu.rows().iter().filter(|r| r.able).collect();
    assert_eq!(able.len(), 1);
    assert_eq!(able[0].label, "Detailed look");
}

#[test]
fn a_fabricator_offers_what_it_makes_and_the_work_when_all_is_in() {
    let (mut engine, who) = room();
    let level = engine.base_level_mut();
    level.tile_map.set_tile(5, 4, TileKind::Fabricator).unwrap();
    let menu = open(&engine, who, 5, 4);
    let choose = |r: &&OrderRow| r.choice == OrderChoice::Fabricator;
    assert!(menu.rows().iter().find(choose).expect("its window").able);
    assert!(!labels(&menu).contains(&"Work at it"));
    let run = fabricator::Fabricating {
        making: Some(fabricator::Run {
            recipe: 1,
            fill: vec![148.into()],
            maker: fabricator::Maker::Anyone,
            plan: None,
        }),
        loaded: vec![1],
        ..Default::default()
    };
    let level = engine.base_level_mut();
    level.fabricators.insert((5, 4), run);
    level.power.powered = vec![(5, 4)];
    assert!(labels(&open(&engine, who, 5, 4)).contains(&"Work at it"));
}

#[test]
fn a_refinery_offers_its_switch_and_the_ore_left_in_it() {
    let (mut engine, who) = room();
    let level = engine.base_level_mut();
    level.tile_map.set_tile(5, 4, TileKind::Refinery).unwrap();
    assert!(labels(&open(&engine, who, 5, 4)).contains(&"Switch off"));
    engine.switch_machine(Position::primary(5, 4), false);
    let menu = open(&engine, who, 5, 4);
    let on = |r: &&OrderRow| r.label == "Switch on";
    let row = menu.rows().iter().find(on).expect("a switch");
    assert_eq!(row.choice, OrderChoice::Switch(true));
    let refine = "Refine the ore in it";
    assert!(!labels(&menu).contains(&refine));
    let load = refining::Refining {
        ore: 96,
        variant: None,
        count: 1,
        done: 0,
    };
    engine.base_level_mut().refining.insert((5, 4), load);
    let menu = open(&engine, who, 5, 4);
    let row = menu.rows().iter().find(|r| r.label == refine).unwrap();
    assert!(!row.able, "it is off");
}

#[test]
fn the_fallen_have_a_page_of_what_they_have() {
    let (mut engine, who) = room();
    let at = Position::primary(5, 4);
    let raider = crate::game::ai::raiders::spawn_raider(
        &mut engine.ecs,
        at,
        crate::game::ai::raiders::RAIDER_FACTION,
    );
    let takes = |menu: &OrderMenu| labels(menu).iter().any(|l| l.starts_with("Take from"));
    assert!(!takes(&open(&engine, who, 5, 4)), "still on their feet");
    let mut body = engine.ecs.get_mut::<crate::game::medical::Body>(raider);
    body.as_mut().unwrap().dead = true;
    let mut menu = open(&engine, who, 5, 4);
    let title = format!("Take from {}...", engine.fallen_at(at)[0].name);
    assert_eq!(choose(&mut menu, &title), OrderEffect::None);
    assert_eq!(labels(&menu)[0], "Everything");
    assert!(labels(&menu).contains(&"Red Bandana"));
    let id = engine.fallen_at(at)[0].id;
    let all = PawnOrder::Loot {
        who: id,
        item: None,
        at,
    };
    assert_eq!(menu.rows()[0].choice, OrderChoice::Order(all));
    assert!(menu.rows()[0].able);
}
