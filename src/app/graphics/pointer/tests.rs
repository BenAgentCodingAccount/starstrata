//! Tests of showing where something is: the marks in the free camera's view,
//! the arrow of the possessed, and what ends them.

use super::*;
use crate::app::graphics::pictures::Shown as Window;
use starstrata::game::alert_log::AlertLog;
use starstrata::game::medical::Body;

const WIN: (u32, u32) = (1280, 720);

fn show_in(w: &mut Window, target: Target) -> bool {
    let shown = show(target, &mut w.engine, &mut w.backend, &mut w.ui);
    w.compose();
    shown
}

/// How many white marks there are on the floor in view.
fn marks(w: &mut Window) -> usize {
    let marks = w.compose().marks;
    let white = marks.iter().filter(|m| m.color == (255, 255, 255, 255));
    white.count()
}

fn possessed() -> (Window, Position) {
    let w = Window::new(WIN, false);
    let here = w.engine.player_position().unwrap();
    (w, here)
}

#[test]
fn the_tile_is_marked_until_the_view_moves_on() {
    let (mut w, here) = possessed();
    w.free();
    for ended_by in ["a pan", "another level", "possessing someone"] {
        assert!(show_in(&mut w, Target::Place(here)));
        assert_eq!(marks(&mut w), 8, "two arms a corner");
        match ended_by {
            "a pan" => w.ui.pointer.view_moved(),
            "another level" => assert!(w.engine.look_at_next_level(false)),
            _ => {
                let who = w.engine.first_person().unwrap();
                w.engine.set_player(who);
            }
        }
        assert_eq!(marks(&mut w), 0, "{ended_by}");
        assert_eq!(w.ui.pointer.target(), None, "{ended_by}");
        w.free();
    }
}

#[test]
fn an_alert_leads_there_until_it_is_over_or_clicked_again() {
    let (mut w, _) = possessed();
    let hurt = w.engine.roster().last().unwrap().who;
    w.engine.ecs.get_mut::<Body>(hurt).unwrap().knocked_ticks = 5000;
    for _ in 0..10 {
        w.engine.tick();
    }
    let target = Target::Alert(AlertKind::CrewDown);
    assert!(show_in(&mut w, target));
    assert!(w.engine.player().is_some(), "still them");
    assert!(w.ui.pointer.0.as_ref().unwrap().way.is_some());
    assert!(!show_in(&mut w, target), "clicked again");
    assert_eq!(w.ui.pointer.target(), None);
    assert!(show_in(&mut w, target));
    w.engine.ecs.resource_mut::<AlertLog>().open.clear();
    w.compose();
    assert_eq!(w.ui.pointer.target(), None, "it is over");
}

#[test]
fn there_the_arrow_ends_and_the_mark_stays_until_they_go_on() {
    let (mut w, here) = possessed();
    let who = w.engine.player().unwrap();
    let at = |w: &mut Window, x: u16| {
        w.engine.ecs.entity_mut(who).insert(here.with_xy(x, here.y));
        w.compose();
        w.ui.pointer.0.as_ref().map(|s| s.arrived)
    };
    assert!(show_in(&mut w, Target::Place(here)));
    assert_eq!(at(&mut w, here.x), Some(true));
    assert_eq!(at(&mut w, here.x + 5), Some(true));
    assert_eq!(at(&mut w, here.x + 7), None);
}

#[test]
fn letting_go_of_them_ends_it() {
    let (mut w, here) = possessed();
    assert!(show_in(
        &mut w,
        Target::Place(here.with_xy(here.x + 9, here.y))
    ));
    w.free();
    w.compose();
    assert_eq!(w.ui.pointer.target(), None);
}
