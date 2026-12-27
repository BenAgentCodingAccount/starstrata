use super::super::pictures::{push_off, Shown};
use super::*;
use starstrata::game::world::PlayerCommand;

/// Pixels on the switch of `module`.
fn switch(s: &Shown, module: SuitModule) -> (i32, i32) {
    let view = s.engine.suit_view().unwrap();
    let size = (s.backend.width(), s.backend.height());
    let mut all = (0..size.1 as i32).map(|y| (100, y));
    all.find(|&at| suit::module_at(&view, size, at) == Some(module))
        .unwrap()
}

#[test]
fn a_click_switches_the_thrusters_and_empty_places_say_so() {
    let mut s = Shown::new((1280, 720), false);
    push_off(&mut s, 0);
    s.compose();
    let armed = |s: &Shown| s.engine.player_adrift().unwrap().rcs_armed;
    assert!(armed(&s));
    for on in [false, true] {
        let (x, y) = switch(&s, SuitModule::Rcs);
        s.send(&[StarstrataInput::MouseRight { x, y }]);
        s.engine.tick();
        assert_eq!(armed(&s), !on, "only the left button");
        s.send(&[StarstrataInput::MouseLeft { x, y }]);
        s.engine.tick();
        s.compose();
        assert_eq!(armed(&s), on);
    }
    let (x, y) = switch(&s, SuitModule::Jetpack);
    s.send(&[StarstrataInput::MouseLeft { x, y }]);
    assert_eq!(s.ui.current_message(), Some("No jetpack fitted"));
}

#[test]
fn it_measures_the_air_used_breathing_and_burning() {
    let mut s = Shown::new((1280, 720), false);
    push_off(&mut s, 0);
    let mut a_second = |command: Option<PlayerCommand>| {
        for _ in 0..11 {
            command.into_iter().for_each(|c| s.engine.enqueue(c));
            s.engine.tick();
            s.compose();
        }
        s.ui.suit.air_use()
    };
    let breathing = a_second(None);
    assert_eq!(breathing.per_minute, 50, "a tank is 20 minutes");
    assert!((1000..=1200).contains(&breathing.lasts.unwrap()));
    let burning = a_second(Some(PlayerCommand::SteerDrift {
        thrust: 1,
        strafe: 0,
        turn: 0,
    }));
    assert_eq!(burning.per_minute, 3050);
    assert!(burning.lasts.unwrap() < 20);
}
