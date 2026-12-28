//! Tests of the bar's layout: named groups along the bottom, wrapping whole
//! when narrow, a card a person over them, the places at the top, and clicks
//! finding what is drawn there.

use super::*;

fn chip(id: u64, name: &str, health: u8, trouble: Option<Trouble>) -> CrewChip {
    CrewChip {
        id,
        name: name.to_string(),
        job: None,
        health,
        trouble,
        selected: id == 3,
        mood: Some((40, MoodBand::Plain)),
    }
}

fn model() -> BarModel {
    BarModel {
        tool: Some(BarTool::Cancel),
        crew: vec![
            chip(3, "Engineer", 100, None),
            chip(4, "Medic", 20, Some(Trouble::Down)),
        ],
        grids: vec![
            (GridId(0), "Station".to_string(), true),
            (GridId(3), "Derelict".to_string(), false),
        ],
        ..Default::default()
    }
}

#[test]
fn the_bottom_of_a_card_is_their_mood() {
    let m = model();
    let r = button_rect(&m, 1280, 800, BarButton::Crew(4)).unwrap();
    let at = |y| button_at(&m, 1280, 800, (r.x + 20, y));
    assert_eq!(at(r.y + 5), Some(BarButton::Crew(4)));
    assert_eq!(at(r.bottom() - 4), Some(BarButton::Mood(4)));
}

#[test]
fn the_groups_share_a_row_under_the_crew_and_the_places_are_at_the_top() {
    let m = model();
    let at = |b| button_rect(&m, 1280, 800, b).unwrap();
    let tools = at(BarButton::Tool(BarTool::Build));
    assert_eq!(tools.bottom(), 800 - MARGIN);
    for same in [BarButton::Skills, BarButton::Alarm, BarButton::Ship] {
        assert_eq!(at(same).y, tools.y, "{same:?}");
    }
    assert!(at(BarButton::Ship).right() <= 1280 - MARGIN);
    let card = at(BarButton::Crew(4));
    assert!(card.bottom() < tools.y - NAME_H);
    assert_eq!(bar_top(&m, 1280, 800), card.y as u32);
    let place = at(BarButton::Grid(GridId(3)));
    assert_eq!(places_bottom(&m, 1280), Some(place.bottom()));
    assert!(place.y < 60);
}

#[test]
fn nothing_moves_when_a_trader_docks_or_someone_is_hurt() {
    let calm = model();
    let mut busy = model();
    (busy.trader, busy.ship) = (true, true);
    busy.crew[0].trouble = Some(Trouble::Breakdown);
    let rects = |m: &BarModel| -> Vec<Rect> {
        let all = buttons(m, 1280, 720).into_iter();
        all.map(|(_, r)| r).collect()
    };
    assert_eq!(rects(&calm), rects(&busy));
}

#[test]
fn a_narrow_window_wraps_onto_more_rows() {
    let m = model();
    assert!(bar_top(&m, 500, 800) < bar_top(&m, 1280, 800));
    for (_, r) in buttons(&m, 500, 800) {
        assert!(r.right() <= 500 - MARGIN, "{r:?}");
    }
}

#[test]
fn a_click_finds_the_button_drawn_there_and_nothing_elsewhere() {
    let m = model();
    for (button, r) in buttons(&m, 1280, 800) {
        assert_eq!(button_at(&m, 1280, 800, r.centre()), Some(button));
    }
    assert_eq!(button_at(&m, 1280, 800, (600, 300)), None);
}

#[test]
fn a_card_has_a_full_green_bar_and_a_word_only_in_trouble() {
    let drawn = bar_elements(&model(), 1280, 800, None);
    let texts: Vec<&str> = drawn.iter().filter_map(UiElement::text).collect();
    for want in [
        "BUILD", "SPACE", "Schedule", "Station", "Derelict", "Engineer", "Down",
    ] {
        assert!(texts.contains(&want), "{want} in {texts:?}");
    }
    let bar = |color| {
        let all = drawn.iter().filter_map(move |e| match e {
            UiElement::Panel { w, fill, .. } if *fill == color => Some(*w),
            _ => None,
        });
        all.max().unwrap()
    };
    assert!(bar(health_color(100)) > 4 * bar(health_color(20)));
    let well = bar_elements(
        &BarModel {
            crew: vec![chip(3, "Engineer", 100, None)],
            ..Default::default()
        },
        1280,
        800,
        None,
    );
    let words = ["Down", "Bleeding", "Breakdown"];
    assert!(!well
        .iter()
        .any(|e| e.text().is_some_and(|t| words.contains(&t))));
}
