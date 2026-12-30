//! Tests of coming to a wall screen and using it.

use super::super::super::pictures::Shown;
use super::super::super::selection;
use super::*;
use StarstrataInput as I;

/// One of the three in the corridor that show the machines.
const GRAPH: (u16, u16) = (83, 89);

fn shown_at(s: &Shown, (x, y): (u16, u16)) -> Shows {
    let on = Position::primary(x, y);
    s.engine.screen(on, Heading::N).unwrap().0
}

/// Click the `n`th thing a screen can show.
fn choose(s: &mut Shown, n: usize) {
    let name = s.engine.shows_name(s.engine.defs().displays.all_shows()[n]);
    let at = s.find(&name);
    s.click(at, false);
}

fn in_corridor() -> Shown {
    let mut s = Shown::new((1280, 720), false);
    let player = s.engine.player().unwrap();
    let on = Position::primary(GRAPH.0, GRAPH.1);
    s.engine.ecs.entity_mut(player).insert((on, Heading::N));
    s.engine.tick();
    s
}

#[test]
fn e_before_one_opens_it_and_all_that_are_joined_change() {
    let mut s = in_corridor();
    s.send(&[I::Interact]);
    assert!(s.ui.screens.any_open());
    choose(&mut s, 1);
    for x in [82, 83, 84] {
        assert_eq!(shown_at(&s, (x, GRAPH.1)), Shows::Clock);
    }
    s.send(&[I::Back]);
    assert!(!s.ui.screens.any_open());
}

#[test]
fn a_click_on_the_wall_opens_it_in_either_view() {
    for possessed in [true, false] {
        let mut s = in_corridor();
        if !possessed {
            s.engine.release_player();
        }
        s.compose();
        let cam = crate::app::graphics::glue::camera(&mut s.backend).unwrap();
        cam.set_position(83.5, 90.0);
        let at = s.on(Position::primary(GRAPH.0, GRAPH.1 - 1));
        s.click(at, false);
        if !possessed {
            // Nobody was dragged a box round: the button came up.
            selection::follow(&s.engine, &mut s.backend, &s.handler, &mut s.ui);
        }
        assert!(s.ui.screens.any_open(), "possessed: {possessed}");
        choose(&mut s, 2);
        assert_eq!(shown_at(&s, GRAPH), Shows::Power);
    }
}

#[test]
fn from_afar_the_possessed_only_look() {
    let mut s = in_corridor();
    let far = WallScreen::open(&s.engine, Position::primary(95, 89)).unwrap();
    assert_eq!(far.fixed(&s.engine), Some("Go up to it to change it"));
    s.engine.release_player();
    assert_eq!(far.fixed(&s.engine), None);
}

#[test]
fn a_graph_is_zoomed_and_moved() {
    let mut s = in_corridor();
    for _ in 0..3000 {
        s.engine.tick();
    }
    let mut screen = WallScreen::ahead(&s.engine).unwrap();
    let len = screen.length(&s.engine);
    assert!(len >= 50, "{len} entries");
    screen.zoom(3, 1000, &s.engine);
    let (first, last) = screen.view.span(len);
    assert!(first > 0 && last == len, "towards the newest");
    screen.step(-1, &s.engine);
    assert!(screen.view.span(len).0 < first);
}
