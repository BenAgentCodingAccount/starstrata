//! Tests of the alert cards: who they point the view at, what dismissing one
//! does and when it comes back, and the speed they drop.

use super::*;
use crate::app::graphics::pictures::Shown;
use starstrata::game::medical::Body;

const WIN: (u32, u32) = (1280, 720);

fn setup() -> Shown {
    let mut s = Shown::new(WIN, false);
    s.free();
    s.compose();
    s
}

/// Run `ticks`, a frame drawn every ten.
fn run(s: &mut Shown, ticks: u32) {
    for i in 1..=ticks {
        s.engine.tick();
        if i % 10 == 0 {
            s.compose();
        }
    }
}

/// Knock the `n`th of the player's people down for `ticks`.
fn down(s: &mut Shown, n: usize, ticks: u16) {
    let who = s.engine.roster()[n].who;
    let mut body = s.engine.ecs.get_mut::<Body>(who).unwrap();
    body.knocked_ticks = ticks;
}

fn shown(s: &Shown) -> Vec<(AlertKind, usize)> {
    let all = cards(&s.engine, &s.ui).cards.into_iter();
    all.map(|c| (c.kind, c.cases.len())).collect()
}

fn press(s: &mut Shown, hit: CardHit) {
    let sheet = sheet(&s.engine, &s.backend, &s.ui, None);
    let spot = sheet.spots.iter().find(|p| p.1 == hit).expect("it shows").0;
    s.click((spot.x + 4, spot.y + 4), false);
}

#[test]
fn one_card_a_kind_looks_at_each_of_them_in_turn() {
    let mut s = setup();
    down(&mut s, 0, 5000);
    down(&mut s, 1, 5000);
    run(&mut s, 10);
    assert_eq!(shown(&s), [(AlertKind::CrewDown, 2)]);
    let mut looked = Vec::new();
    for _ in 0..3 {
        press(&mut s, CardHit::Look(AlertKind::CrewDown));
        looked.push(s.ui.alerts.shown[&AlertKind::CrewDown]);
    }
    assert_ne!(looked[0], looked[1]);
    assert_eq!(looked[0], looked[2]);
}

#[test]
fn dismissed_it_stays_away_until_another_joins_or_its_time_is_up() {
    let mut s = setup();
    down(&mut s, 0, 50_000);
    run(&mut s, 10);
    press(&mut s, CardHit::Dismiss(AlertKind::CrewDown));
    run(&mut s, 50);
    assert_eq!(shown(&s), []);
    assert_eq!(cards(&s.engine, &s.ui).dismissed, 1);
    down(&mut s, 1, 50_000);
    run(&mut s, 10);
    assert_eq!(shown(&s), [(AlertKind::CrewDown, 2)], "another");
    press(&mut s, CardHit::Dismiss(AlertKind::CrewDown));
    let again = s.engine.defs().alert(AlertKind::CrewDown).again * 10;
    run(&mut s, again - 10);
    assert_eq!(shown(&s), []);
    run(&mut s, 20);
    assert_eq!(shown(&s), [(AlertKind::CrewDown, 2)], "time is up");
}

#[test]
fn a_serious_one_slows_the_game_to_1x_unless_set_not_to() {
    for (on, speed) in [(true, SimSpeed::Normal), (false, SimSpeed::SuperFast)] {
        let mut s = setup();
        s.ui.settings.slow_on_alert = on;
        s.ui.time.set(SimSpeed::SuperFast);
        down(&mut s, 0, 500);
        run(&mut s, 10);
        assert_eq!(s.ui.time.speed(), SimSpeed::SuperFast, "not that serious");
        s.engine.debug_spawn_raiders();
        run(&mut s, 10);
        assert_eq!(shown(&s)[0].0, AlertKind::Hostiles, "the worst first");
        assert_eq!(s.ui.time.speed(), speed);
    }
}

#[test]
fn possessed_a_card_and_a_line_of_the_window_lead_there_and_dismissing_ends_it() {
    let mut s = Shown::new(WIN, false);
    s.compose();
    down(&mut s, 1, 5000);
    run(&mut s, 10);
    press(&mut s, CardHit::Look(AlertKind::CrewDown));
    assert!(!s.ui.screens.any_open());
    assert_eq!(
        s.ui.pointer.target(),
        Some(Target::Alert(AlertKind::CrewDown))
    );
    let number = s.engine.alert_log().open[0].number;
    open_window(&s.engine, &mut s.ui);
    let screen = AlertsScreen::open(&s.engine, &s.ui);
    let sheet = alerts_sheet(&screen.view(&s.engine), WIN, None);
    let mut spots = sheet.spots.iter();
    let line = spots.find(|p| p.1 == AlertsWindowHit::Look(number));
    let r = line.expect("its line").0;
    s.click((r.x + 6, r.y + 6), false);
    assert!(!s.ui.screens.any_open(), "to see where to go");
    assert_eq!(s.ui.pointer.target(), Some(Target::Case(number)));
    press(&mut s, CardHit::Look(AlertKind::CrewDown));
    open_window(&s.engine, &mut s.ui);
    let sheet = alerts_sheet(&screen.view(&s.engine), WIN, None);
    let all = sheet
        .spots
        .iter()
        .find(|p| p.1 == AlertsWindowHit::DismissAll);
    let at = all.expect("something to dismiss").0.centre();
    s.click(at, false);
    assert_eq!(shown(&s), []);
    assert_eq!(s.ui.pointer.target(), None);
    s.send(&[StarstrataInput::Back]);
    assert!(!s.ui.screens.any_open());
}
