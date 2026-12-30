//! Unit tests for the mouse controls.

use super::*;
use crate::game::GameEngine;

fn at(x: u16, y: u16, facing: Heading) -> PlayerAt {
    PlayerAt { x, y, facing }
}

#[test]
fn reach_cone_turn_and_far() {
    let p = at(10, 10, Heading::S);
    assert_eq!(reach(p, 10, 10, Span::Cone), Reach::InReach);
    assert_eq!(reach(p, 11, 11, Span::Cone), Reach::InReach);
    assert_eq!(reach(p, 11, 10, Span::Cone), Reach::Turn(1, 0));
    assert_eq!(reach(p, 10, 9, Span::Cone), Reach::Turn(0, -1));
    // Behind-left diagonal: turning left brings it into the cone.
    assert_eq!(reach(p, 9, 9, Span::Cone), Reach::Turn(-1, 0));
    assert_eq!(reach(p, 10, 14, Span::Cone), Reach::TooFar(None));
    assert_eq!(reach(p, 15, 11, Span::Cone), Reach::TooFar(Some((1, 0))));
}

#[test]
fn reach_ahead_only_for_building() {
    let p = at(10, 10, Heading::S);
    assert_eq!(reach(p, 10, 11, Span::Ahead), Reach::InReach);
    assert_eq!(reach(p, 9, 10, Span::Ahead), Reach::Turn(-1, 0));
    assert!(matches!(reach(p, 11, 11, Span::Ahead), Reach::TooFar(_)));
    assert!(matches!(reach(p, 10, 10, Span::Ahead), Reach::TooFar(_)));
}

/// Demo scene, player north of the door at (94, 92) at `(x, y)`.
fn door_look(engine: &GameEngine) -> TileLook {
    engine.look_at(94, 92).expect("door")
}

#[test]
fn left_click_door_in_reach_uses_it() {
    let engine = GameEngine::new_demo_scene();
    let look = door_look(&engine);
    let effect = left_click(&look, at(93, 91, Heading::S));
    assert_eq!(
        effect,
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::UseTile { dx: 1, dy: 1 }],
            message: None
        }
    );
}

#[test]
fn left_click_near_unfaced_door_turns_and_opens_it() {
    let engine = GameEngine::new_demo_scene();
    let look = door_look(&engine);
    let effect = left_click(&look, at(93, 92, Heading::N));
    assert_eq!(
        effect,
        ClickEffect::Enqueue {
            commands: vec![
                PlayerCommand::Face { dx: 1, dy: 0 },
                PlayerCommand::UseTile { dx: 1, dy: 0 }
            ],
            message: None
        }
    );
}

#[test]
fn left_click_far_door_turns_and_says_too_far() {
    let engine = GameEngine::new_demo_scene();
    let look = door_look(&engine);
    let effect = left_click(&look, at(94, 80, Heading::W));
    assert_eq!(
        effect,
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Face { dx: 0, dy: 1 }],
            message: Some(TOO_FAR)
        }
    );
}

#[test]
fn left_click_item_picks_up_and_wall_opens_a_look() {
    let engine = GameEngine::new_demo_scene();
    let wrench = engine.look_at(77, 100).expect("wrench tile");
    match left_click(&wrench, at(77, 99, Heading::S)) {
        ClickEffect::Enqueue { commands, .. } => {
            assert!(matches!(commands[..], [PlayerCommand::PickUp { .. }]))
        }
        other => panic!("expected a pick-up, got {other:?}"),
    }
    let wall = engine.look_at(64, 78).expect("the station's corner wall");
    assert!(matches!(
        left_click(&wall, at(1, 1, Heading::S)),
        ClickEffect::Look(_)
    ));
}

#[test]
fn context_menu_rows_for_a_door() {
    let engine = GameEngine::new_demo_scene();
    let mut look = door_look(&engine);
    // The demo's door is in an unlit room; seen in the light, it offers
    // its sites too.
    look.light = 15;
    let rows = crate::render::snapshot::site_menu_at(&engine, 94, 92);
    let menu = ContextMenu::open(&look, (5, 5), &rows);
    let labels: Vec<&str> = menu.rows.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels.first(), Some(&"Open"));
    assert!(labels.contains(&"Deconstruct"));
    assert_eq!(labels.last(), Some(&"Detailed look"));
}

#[test]
fn in_the_dark_the_menu_drops_sites_and_building_but_not_climbing() {
    let engine = GameEngine::new_demo_scene();
    let mut look = door_look(&engine);
    look.light = 0;
    look.climb = (true, false);
    let rows = crate::render::snapshot::site_menu_at(&engine, 94, 92);
    assert!(!rows.is_empty(), "the door has site rows in the light");
    let menu = ContextMenu::open(&look, (5, 5), &rows);
    let labels: Vec<&str> = menu.rows.iter().map(|(l, _)| l.as_str()).collect();
    // Feel for the door, feel for the ladder, look: no sites, no Build.
    assert_eq!(labels, vec!["Open", "Climb up", "Detailed look"]);
}

#[test]
fn menu_use_turns_and_acts_in_one_go() {
    let mut engine = GameEngine::new_demo_scene();
    let look = door_look(&engine);
    let effect = apply_choice(&MenuChoice::Use, &look, at(93, 92, Heading::N));
    assert_eq!(
        effect,
        ClickEffect::Enqueue {
            commands: vec![
                PlayerCommand::Face { dx: 1, dy: 0 },
                PlayerCommand::UseTile { dx: 1, dy: 0 }
            ],
            message: None
        }
    );
    // Enqueued together, they open the door in one tick.
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert((crate::game::Position::primary(93, 92), Heading::N));
    if let ClickEffect::Enqueue { commands, .. } = effect {
        for c in commands {
            engine.enqueue(c);
        }
    }
    engine.tick();
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: true })
    );
}

#[test]
fn tooltip_names_state_and_hides_in_the_dark() {
    let engine = GameEngine::new_demo_scene();
    let mut look = door_look(&engine);
    look.light = 10;
    assert_eq!(tooltip_lines(&look, false, false)[0], "Door (closed)");
    look.light = 0;
    assert_eq!(tooltip_lines(&look, false, false), vec!["Too dark to see"]);
    assert_eq!(tooltip_lines(&look, false, true)[0], "Door (closed)");
    let debug = tooltip_lines(&look, true, false);
    assert!(debug.iter().any(|l| l.starts_with("Tile (94, 92)")));
}

#[test]
fn window_pixels_scale_to_the_framebuffer() {
    assert_eq!(
        window_to_framebuffer(400.0, 300.0, (1600, 1200), (800, 600)),
        (200.0, 150.0)
    );
}

#[test]
fn tooltip_through_space_names_a_room_below_only_as_its_roof() {
    use crate::game::world::Position;
    use crate::game::GridId;
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let (dx, dy) = crate::game::demo_levels::UPPER_DECK.min;
    *engine.ecs.get_mut::<Position>(player).unwrap() =
        Position::new(GridId::PRIMARY, dx + 2, dy + 2, 1);
    // Engineering's machine on level 0, under Space on level +1.
    let look = engine.look_at(76, 95).expect("on the map");
    assert_eq!(
        tooltip_lines(&look, false, true),
        vec!["Space", "Below: Roof"]
    );
}

/// Demo scene: the stocked storage unit at (105, 95), seen in the light.
fn storage_look(engine: &GameEngine) -> TileLook {
    let mut look = engine.look_at(105, 95).expect("storage");
    look.light = 15;
    look
}

#[test]
fn a_storage_tile_offers_open_storage_and_a_click_opens_it_in_reach() {
    let engine = GameEngine::new_demo_scene();
    let look = storage_look(&engine);
    let unit = look.storage.expect("the tile has a unit");
    let menu = ContextMenu::open(&look, (5, 5), &[]);
    let open = menu.rows.iter().find(|(l, _)| l == "Open storage");
    assert_eq!(open.map(|(_, c)| c), Some(&MenuChoice::Open(unit)));
    // Next to it, facing away: it opens all the same.
    let near = at(106, 96, Heading::S);
    assert_eq!(
        apply_choice(&MenuChoice::Open(unit), &look, near),
        ClickEffect::OpenContainer(unit)
    );
    assert_eq!(left_click(&look, near), ClickEffect::OpenContainer(unit));
    // Far: the player turns and is told.
    let far = at(113, 95, Heading::S);
    assert!(matches!(
        left_click(&look, far),
        ClickEffect::Enqueue {
            message: Some(TOO_FAR),
            ..
        }
    ));
}

#[test]
fn a_box_on_the_floor_offers_open_and_pick_up() {
    let mut engine = GameEngine::new_demo_scene();
    let (x, y) = (90, 91);
    let item = engine.defs().new_item(19, 1);
    let _ = engine.spawn_with_id((crate::game::world::Position::primary(x, y), item));
    let mut look = engine.look_at(x, y).unwrap();
    look.light = 15;
    let menu = ContextMenu::open(&look, (5, 5), &[]);
    let labels: Vec<&str> = menu.rows.iter().map(|(l, _)| l.as_str()).collect();
    assert!(labels.contains(&"Open Box"), "{labels:?}");
    assert!(labels.contains(&"Pick up Box"), "{labels:?}");
}

#[test]
fn a_wall_light_shows_in_the_look_and_a_click_under_it_switches_it() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    // The galley's light over (80, 79), on the north wall.
    let look = engine.look_at(80, 79).unwrap();
    assert_eq!(look.fixtures.len(), 1);
    assert_eq!(look.fixtures[0].label(), "Wall light (on)");
    assert!(
        LookScreen::detailed(&look)
            .lines
            .contains(&"Wall light (on)".into()),
        "the look window lists it"
    );
    let menu = ContextMenu::open(&look, (5, 5), &[]);
    let switch = menu.rows.iter().find(|(l, _)| l == "Switch off wall light");
    assert_eq!(switch.map(|(_, c)| c), Some(&MenuChoice::Use));
    // From the tile below, facing it: the click uses the tile.
    assert_eq!(
        left_click(&look, at(80, 80, Heading::N)),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::UseTile { dx: 0, dy: -1 }],
            message: None,
        }
    );
    // With the cable run under it gone, no power.
    engine
        .tile_map_mut()
        .set_laid(80, 79, crate::game::world::SubfloorSet::EMPTY)
        .unwrap();
    for x in [79, 81] {
        engine
            .tile_map_mut()
            .set_laid(x, 79, crate::game::world::SubfloorSet::EMPTY)
            .unwrap();
    }
    engine
        .tile_map_mut()
        .set_laid(80, 80, crate::game::world::SubfloorSet::EMPTY)
        .unwrap();
    engine.tick();
    let dark = engine.look_at(80, 79).unwrap();
    assert_eq!(dark.fixtures[0].label(), "Wall light (no power)");
}

#[test]
fn beside_a_wall_the_build_menu_hangs_a_light_or_takes_one_down() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let stand = |engine: &mut GameEngine, x, y| {
        *engine
            .ecs
            .get_mut::<crate::game::world::Position>(player)
            .unwrap() = crate::game::world::Position::primary(x, y);
    };
    let labels = |engine: &GameEngine, x, y| -> Vec<String> {
        crate::render::snapshot::site_menu_at(engine, x, y)
            .into_iter()
            .map(|r| r.label)
            .collect()
    };
    // Below a bare stretch of the north wall: a light to hang.
    stand(&mut engine, 81, 93);
    assert!(labels(&engine, 81, 92).contains(&"Wall light".to_string()));
    // Below the light already there: its removal instead.
    stand(&mut engine, 78, 93);
    let here = labels(&engine, 78, 92);
    assert!(here.contains(&"Remove wall light".to_string()), "{here:?}");
    assert!(!here.contains(&"Wall light".to_string()), "{here:?}");
    // Not beside the wall: nothing to hang.
    stand(&mut engine, 76, 94);
    assert!(!labels(&engine, 76, 92).contains(&"Wall light".to_string()));
    // In the right-click menu the light sits under Build..., the removal
    // gets a row of its own.
    let rows = crate::render::snapshot::site_menu_at(&engine, 78, 92);
    stand(&mut engine, 78, 93);
    let rows_here = crate::render::snapshot::site_menu_at(&engine, 78, 92);
    let mut look = engine.look_at(78, 92).unwrap();
    look.light = 15;
    let menu = ContextMenu::open(&look, (5, 5), &rows_here);
    let menu_labels: Vec<&str> = menu.rows.iter().map(|(l, _)| l.as_str()).collect();
    assert!(
        menu_labels.contains(&"Remove wall light"),
        "{menu_labels:?}"
    );
    assert!(rows.iter().all(|r| r.label != "Remove wall light"));
}

/// Something damaged offers a repair that says what it takes.
#[test]
fn the_menu_offers_a_repair_with_its_cost() {
    let mut engine = GameEngine::new_demo_scene();
    let mut look = door_look(&engine);
    look.light = 15;
    let repairs = |engine: &GameEngine| -> Vec<String> {
        let rows = crate::render::snapshot::site_menu_at(engine, 94, 92);
        let menu = ContextMenu::open(&look, (5, 5), &rows);
        let labels = menu.rows.into_iter().map(|(label, _)| label);
        labels.filter(|l| l.starts_with("Repair")).collect()
    };
    assert!(repairs(&engine).is_empty(), "a whole door needs none");
    engine.tile_map_mut().set_damage(94, 92, 1).unwrap();
    let labels = repairs(&engine);
    assert_eq!(labels.len(), 1);
    assert!(labels[0].contains("1 Steel Sheet"), "{labels:?}");
}

#[test]
fn what_is_held_goes_down_where_the_click_was() {
    let me = PlayerAt {
        x: 5,
        y: 5,
        facing: Heading::E,
    };
    let spot = crate::game::spots::Spot { x: -16, y: 16 };
    let place = PlayerCommand::Place {
        item: 7,
        count: u16::MAX,
        dx: 1,
        dy: 0,
        spot,
    };
    let ClickEffect::Enqueue { commands, message } = put_down(7, (6.25, 5.75), me) else {
        panic!("a command");
    };
    assert_eq!((commands, message), (vec![place], None));
    let ClickEffect::Enqueue { message, .. } = put_down(7, (9.5, 5.5), me) else {
        panic!("a command");
    };
    assert_eq!(message, Some(TOO_FAR));
}
