use super::*;
use crate::game::spacewalk::test_kit::{pushed_off, suit_up};
use crate::game::GameEngine;

const WIN: (u32, u32) = (1280, 720);

fn words_of(view: &SuitView, air: AirUse) -> String {
    let drawn = elements(view, air, WIN, None).into_iter();
    let words = drawn.filter_map(|e| match e {
        UiElement::Label { text, .. } => Some(text.to_string()),
        _ => None,
    });
    words.collect::<Vec<_>>().join("|")
}

#[test]
fn indoors_it_is_small_and_has_no_switches() {
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    suit_up(&mut engine, who);
    let view = engine.suit_view().unwrap();
    let words = words_of(&view, AirUse::default());
    assert!(words.contains("100%") && words.contains("VALVE|shut"));
    assert!(!words.contains("RCS"));
    let all = (0..720).map(|y| module_at(&view, WIN, (100, y)));
    assert!(all.into_iter().flatten().next().is_none());
    assert!(covers(&view, WIN, (100, 60)) && !covers(&view, WIN, (100, 300)));
}

#[test]
fn outside_it_has_a_switch_for_every_module_and_marks_a_burn() {
    let view = pushed_off(true).0.suit_view().unwrap();
    let burn = AirUse {
        per_minute: 3050,
        lasts: Some(19),
    };
    let words = words_of(&view, burn);
    for word in [
        "1.50",
        "BURNING",
        "0:19",
        "EMERGENCY RCS",
        "JETPACK",
        "COMBAT ARMOR HUD",
    ] {
        assert!(words.contains(word), "{word} in {words}");
    }
    let mut found: Vec<SuitModule> = (0..720)
        .filter_map(|y| module_at(&view, WIN, (100, y)))
        .collect();
    found.dedup();
    assert_eq!(found, SuitModule::ALL);
}
