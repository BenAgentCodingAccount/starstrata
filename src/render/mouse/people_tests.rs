//! Tests of the right-click menu's rows on people: treating and scanning
//! with what the player holds.

use super::*;
use crate::game::GameEngine;

fn at(x: u16, y: u16, facing: Heading) -> PlayerAt {
    PlayerAt { x, y, facing }
}

/// A lit look at the tile of the first crew member, by `PersistId`.
fn crew_look(engine: &mut GameEngine) -> TileLook {
    use crate::game::world::{PersistId, Position};
    let mut query = engine
        .ecs
        .query_filtered::<(&PersistId, &Position), bevy_ecs::query::With<crate::game::test_room::Crew>>();
    let mut crew: Vec<(u64, Position)> = query.iter(&engine.ecs).map(|(i, p)| (i.0, *p)).collect();
    crew.sort_unstable_by_key(|c| c.0);
    let pos = crew[0].1;
    let mut look = engine.look_at(pos.x, pos.y).expect("their tile");
    look.light = 15;
    assert!(!look.crew.is_empty());
    look
}

fn held(treats: bool, scans: bool) -> HeldTool {
    HeldTool {
        id: 77,
        name: "Gauze".to_string(),
        treats,
        scans,
        hangs: false,
    }
}

#[test]
fn holding_care_or_an_analyzer_adds_rows_for_each_person() {
    let mut engine = GameEngine::new_demo_scene();
    let look = crew_look(&mut engine);
    let crew = look.crew[0].clone();
    let plain = ContextMenu::open(&look, (5, 5), &[]);
    let rows = plain.rows.len();
    assert_eq!(plain.clone().with_held(None).rows.len(), rows);
    let menu = plain.clone().with_held(Some(&held(true, false)));
    let treat = format!("Treat {} with Gauze", crew.role);
    let found = menu
        .rows
        .iter()
        .find(|(l, _)| *l == treat)
        .map(|(_, c)| c.clone());
    assert_eq!(
        found,
        Some(MenuChoice::Treat {
            patient: crew.id,
            item: 77
        })
    );
    assert_eq!(menu.rows.last().unwrap().0, "Detailed look", "still last");
    let menu = plain.with_held(Some(&held(false, true)));
    let scan = format!("Scan {}", crew.role);
    assert!(menu
        .rows
        .iter()
        .any(|(l, c)| *l == scan && *c == MenuChoice::Scan(crew.id)));
}

#[test]
fn treating_reaches_all_round_but_not_far() {
    let mut engine = GameEngine::new_demo_scene();
    let look = crew_look(&mut engine);
    let choice = MenuChoice::Treat {
        patient: 1,
        item: 2,
    };
    let behind = at(look.x, look.y - 1, Heading::N);
    assert_eq!(
        apply_choice(&choice, &look, behind),
        ClickEffect::Treat {
            patient: 1,
            item: 2
        }
    );
    let far = at(look.x, look.y - 5, Heading::N);
    assert_eq!(
        apply_choice(&MenuChoice::Scan(1), &look, far),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Face { dx: 0, dy: 1 }],
            message: Some(TOO_FAR),
        }
    );
}

#[test]
fn inspecting_a_hurt_crew_member_names_their_injuries() {
    use crate::game::view::InjuryView;
    let mut engine = GameEngine::new_demo_scene();
    let mut look = crew_look(&mut engine);
    look.crew[0].injuries = Some(InjuryView {
        brute: 2,
        burn: 0,
        bleeding: true,
        pale: false,
        unconscious: false,
        not_breathing: false,
        dead: false,
    });
    let id = look.crew[0].id;
    let lines = LookScreen::inspect(&look, id).lines;
    assert!(lines.contains(&"Is badly bruised".to_string()), "{lines:?}");
    assert!(lines.contains(&"Is bleeding".to_string()));
}

#[test]
fn people_can_be_pulled_and_let_go_from_the_menu() {
    let mut engine = GameEngine::new_demo_scene();
    let look = crew_look(&mut engine);
    let crew = look.crew[0].clone();
    let menu = ContextMenu::open(&look, (5, 5), &[]).with_pull(None);
    let pull = format!("Pull {}", crew.role);
    assert!(menu
        .rows
        .iter()
        .any(|(l, c)| *l == pull && *c == MenuChoice::Pull(crew.id)));
    assert_eq!(menu.rows.last().unwrap().0, "Detailed look");
    let menu = ContextMenu::open(&look, (5, 5), &[]).with_pull(Some(crew.id));
    let stop = format!("Stop pulling {}", crew.role);
    assert!(menu
        .rows
        .iter()
        .any(|(l, c)| *l == stop && *c == MenuChoice::StopPull));
    let far = at(look.x, look.y - 5, Heading::N);
    assert_eq!(
        apply_choice(&MenuChoice::StopPull, &look, far),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Pull { target: None }],
            message: None,
        }
    );
}

#[test]
fn a_body_scanner_reads_whoever_lies_on_it_when_powered() {
    let engine = GameEngine::new_demo_scene();
    let mut look = engine.look_at(80, 90).expect("a corridor tile");
    look.light = 15;
    look.tile_use = crate::game::defs::Use::Scan;
    look.power_draw = 4;
    look.powered = true;
    look.crew.clear();
    let beside = at(look.x + 1, look.y, Heading::W);
    let said = |message| ClickEffect::Enqueue {
        commands: Vec::new(),
        message: Some(message),
    };
    assert_eq!(left_click(&look, beside), said(NOBODY_TO_SCAN));
    look.lying = Some(7);
    assert_eq!(left_click(&look, beside), ClickEffect::Scan(7));
    let menu = ContextMenu::open(&look, (5, 5), &[]);
    assert_eq!(
        menu.rows[0],
        ("Read the scanner".to_string(), MenuChoice::Use)
    );
    assert_eq!(
        apply_choice(&MenuChoice::Use, &look, beside),
        ClickEffect::Scan(7)
    );
    look.powered = false;
    assert_eq!(left_click(&look, beside), said(NO_POWER));
}

#[test]
fn iv_rows_hang_a_bag_and_hook_up_whoever_lies_beside_it() {
    let engine = GameEngine::new_demo_scene();
    let mut look = engine.look_at(80, 90).expect("a corridor tile");
    look.light = 15;
    look.crew.clear();
    let beside = at(81, 90, Heading::W);
    look.lying = Some(5);
    look.iv = Some(false);
    let menu = ContextMenu::open(&look, (5, 5), &[]);
    let hook = MenuChoice::HookIv {
        patient: 5,
        hook: true,
    };
    assert!(menu
        .rows
        .iter()
        .any(|(l, c)| l == "Hook up the IV" && *c == hook));
    assert_eq!(
        apply_choice(&hook, &look, beside),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::HookIv {
                patient: 5,
                hook: true
            }],
            message: None,
        }
    );
    look.iv = Some(true);
    let menu = ContextMenu::open(&look, (5, 5), &[]);
    assert!(menu.rows.iter().any(|(l, _)| l == "Unhook the IV"));
    look.tile = crate::game::world::TileKind::IvStand;
    let bag = HeldTool {
        hangs: true,
        ..held(false, false)
    };
    let menu = ContextMenu::open(&look, (5, 5), &[]).with_held(Some(&bag));
    let hang = menu.rows.iter().find(|(l, _)| l.starts_with("Hang "));
    assert_eq!(hang.map(|(_, c)| c.clone()), Some(MenuChoice::HangIv(77)));
    assert_eq!(
        apply_choice(&MenuChoice::HangIv(77), &look, beside),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::HangIv {
                item: 77,
                dx: -1,
                dy: 0
            }],
            message: None,
        }
    );
}

#[test]
fn a_powered_sleeper_with_someone_in_it_offers_its_reagents() {
    use crate::game::medical::Reagent;
    let engine = GameEngine::new_demo_scene();
    let mut look = engine.look_at(80, 90).expect("a corridor tile");
    look.light = 15;
    look.crew.clear();
    look.tile = crate::game::world::TileKind::Sleeper;
    look.powered = true;
    look.lying = Some(5);
    let stock = [(Reagent::Dexalin, "Dexalin".to_string())];
    let menu = ContextMenu::open(&look, (5, 5), &[]).with_sleeper(&stock);
    let inject = MenuChoice::SleeperInject(Reagent::Dexalin);
    assert!(menu
        .rows
        .iter()
        .any(|(l, c)| l == "Inject Dexalin" && *c == inject));
    assert_eq!(
        menu.rows.last().map(|(l, _)| l.as_str()),
        Some("Detailed look")
    );
    assert_eq!(
        apply_choice(&inject, &look, at(80, 91, Heading::N)),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::SleeperInject {
                dx: 0,
                dy: -1,
                reagent: Reagent::Dexalin
            }],
            message: None,
        }
    );
    look.powered = false;
    let menu = ContextMenu::open(&look, (5, 5), &[]).with_sleeper(&stock);
    assert!(!menu.rows.iter().any(|(l, _)| l.starts_with("Inject")));
}

#[test]
fn surgery_rows_name_each_operation_and_step() {
    use crate::game::medical::surgery::SurgeryOption;
    use crate::game::medical::{OperationKind, Organ, SurgeryStep};
    let engine = GameEngine::new_demo_scene();
    let mut look = engine.look_at(80, 90).expect("a corridor tile");
    look.light = 15;
    look.crew.clear();
    look.lying = Some(5);
    let start = Some((OperationKind::Remove, Organ::Heart));
    let options = [
        SurgeryOption {
            start,
            step: SurgeryStep::Incise,
        },
        SurgeryOption {
            start: None,
            step: SurgeryStep::Clamp,
        },
    ];
    let menu = ContextMenu::open(&look, (5, 5), &[]).with_surgery(&options);
    let labels: Vec<&str> = menu.rows.iter().map(|(l, _)| l.as_str()).collect();
    assert!(
        labels.contains(&"Operate: take out the heart"),
        "{labels:?}"
    );
    assert!(
        labels.contains(&"Operate: clamp the bleeders"),
        "{labels:?}"
    );
    assert_eq!(labels.last(), Some(&"Detailed look"));
    let choice = MenuChoice::Operate { patient: 5, start };
    assert_eq!(
        apply_choice(&choice, &look, at(81, 90, Heading::W)),
        ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Operate { patient: 5, start }],
            message: None,
        }
    );
}
