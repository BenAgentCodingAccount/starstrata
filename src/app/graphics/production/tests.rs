//! Tests of the production window: opening it, possessed and not, and what
//! a click on a machine opens.

use starstrata::game::view::ProductionMachine;
use starstrata::game::world::TileKind;
use starstrata::render::ui::{production_sheet, production_tab_rect, ProductionHit};
use starstrata::render::StarstrataInput as I;

use crate::app::graphics::pictures::Shown;

const WIN: (u32, u32) = (1280, 720);

/// Click the first machine of `kind` in the open window.
fn pick(s: &mut Shown, kind: TileKind) -> ProductionMachine {
    let all = s.engine.production();
    let machine = all.iter().find(|m| m.kind == kind).expect("there is one");
    let win = (s.backend.width(), s.backend.height());
    let sheet = production_sheet(&all, 0, win, None);
    let spot = (sheet.spots.iter())
        .find(|p| p.1 == ProductionHit::Machine(machine.at))
        .expect("it is in view");
    s.click(spot.0.centre(), false);
    machine.clone()
}

fn says(s: &mut Shown, words: &str) -> bool {
    let drawn = s.compose().ui;
    drawn.iter().any(|e| e.text() == Some(words))
}

#[test]
fn possessed_the_key_and_the_tab_open_it_and_a_row_its_machine() {
    let mut s = Shown::new(WIN, false);
    s.send(&[I::ToggleProduction]);
    assert!(says(&mut s, "MACHINES"));
    s.send(&[I::ToggleProduction]);
    assert!(!s.ui.screens.any_open(), "the key closes it too");
    let win = (s.backend.width(), s.backend.height());
    s.click(production_tab_rect(win).centre(), false);
    let here = s.engine.player_position();
    let machine = pick(&mut s, TileKind::Fabricator);
    assert!(says(&mut s, &machine.name.to_uppercase()), "from afar");
    assert!(!says(&mut s, "MACHINES"), "in place of the list");
    assert_eq!(s.engine.player_position(), here);
}

#[test]
fn free_a_row_also_points_the_view_at_it() {
    for kind in [TileKind::Stove, TileKind::Refinery] {
        let mut s = Shown::new(WIN, false);
        s.free();
        s.send(&[I::ToggleProduction]);
        let machine = pick(&mut s, kind);
        assert!(s.ui.screens.any_open(), "{kind:?} has a window");
        let (x, y) = s.on(machine.at);
        let (w, h) = (s.backend.width() as i32, s.backend.height() as i32);
        assert!((x - w / 2).abs() < 80 && (y - h / 2).abs() < 80, "{x} {y}");
    }
}
