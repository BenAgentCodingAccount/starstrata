//! Tests of the bar's layout: groups on rows of their own from the bottom
//! up, wrapping when narrow, and clicks finding the button drawn there.

use super::*;

fn chip(id: u64, name: &str, condition: Condition, selected: bool) -> CrewChip {
    CrewChip {
        id,
        name: name.to_string(),
        condition,
        selected,
        mood: Some((40, MoodBand::Plain)),
    }
}

#[test]
fn the_bottom_of_a_chip_is_its_mood() {
    let m = model();
    let r = button_rect(&m, 1200, 800, BarButton::Crew(4)).unwrap();
    let at = |y| button_at(&m, 1200, 800, (r.x + 20, y));
    assert_eq!(at(r.y + 5), Some(BarButton::Crew(4)));
    assert_eq!(at(r.bottom() - 4), Some(BarButton::Mood(4)));
}

fn model() -> BarModel {
    BarModel {
        tool: Some(BarTool::Cancel),
        crew: vec![
            chip(3, "Engineer", Condition::Well, true),
            chip(4, "Medic", Condition::Down, false),
        ],
        grids: vec![
            (GridId(0), "Station".to_string(), true),
            (GridId(3), "Derelict".to_string(), false),
        ],
        alerts: vec![AlertKind::LowFuel, AlertKind::CrewDown],
        skills_open: false,
        alarm: false,
        trader: false,
        ship: false,
        resources_open: false,
    }
}

#[test]
fn each_group_has_its_row_from_the_bottom_up() {
    let m = model();
    let at = |b: BarButton| {
        let all = placed(&m, 1200, 800);
        all.into_iter()
            .find(|(i, _)| i.button == b)
            .map(|(_, r)| r)
            .unwrap()
    };
    let tools = at(BarButton::Tool(BarTool::Build));
    let tab = at(BarButton::Grid(GridId(3)));
    let chip = at(BarButton::Crew(4));
    let pill = at(BarButton::Alert(1));
    assert_eq!(tools.y, (800 - MARGIN - HEIGHT) as i32);
    assert_eq!(tab.y, tools.y, "the grid tabs follow the tools");
    assert!(tab.x > at(BarButton::Tool(BarTool::Cancel)).x);
    assert!(chip.y < tools.y && pill.y < chip.y);
    assert_eq!(bar_top(&m, 1200, 800), pill.y as u32);
}

#[test]
fn a_narrow_window_wraps_a_group_onto_more_rows() {
    let m = model();
    let wide = bar_top(&m, 1200, 800);
    let narrow = bar_top(&m, 300, 800);
    assert!(narrow < wide, "taller when narrow");
    for (_, r) in placed(&m, 300, 800) {
        assert!(r.right() <= 300 - MARGIN as i32 || r.x == MARGIN as i32);
    }
}

#[test]
fn a_click_finds_the_button_drawn_there_and_nothing_elsewhere() {
    let m = model();
    for (item, r) in placed(&m, 1200, 800) {
        let middle = (r.x + r.w as i32 / 2, r.y + r.h as i32 / 2);
        assert_eq!(button_at(&m, 1200, 800, middle), Some(item.button));
    }
    assert_eq!(button_at(&m, 1200, 800, (600, 100)), None);
    let none = BarModel::default();
    assert_eq!(
        bar_top(&none, 1200, 800),
        800 - MARGIN - HEIGHT,
        "the tools are always there"
    );
}

#[test]
fn the_pills_and_dots_say_what_is_wrong() {
    assert_eq!(alert_label(AlertKind::HighCo2), "HIGH CO2");
    let drawn = bar_elements(&model(), 1200, 800, None);
    let texts: Vec<&str> = drawn.iter().filter_map(UiElement::text).collect();
    for want in [
        "Build",
        "Deconstruct",
        "Cancel",
        "Resources",
        "Station",
        "Derelict",
        "Engineer",
        "LOW FUEL",
        "CREW DOWN",
    ] {
        assert!(texts.contains(&want), "{want} in {texts:?}");
    }
    let red = condition_color(Condition::Down);
    let edged = |e: &&UiElement| matches!(e, UiElement::Frame { edge, fill, .. } if *edge == red && *fill != red);
    assert_eq!(drawn.iter().filter(edged).count(), 1, "the medic's chip");
    // What kills now is red, what will is amber.
    let backs = |look: Look| {
        let (fill, ..) = look.colors(false);
        let is = |e: &&UiElement| matches!(e, UiElement::Frame { fill: f, .. } if *f == fill);
        drawn.iter().filter(is).count()
    };
    assert_eq!((backs(Look::Danger), backs(Look::Caution)), (1, 1));
    assert!(drawn.iter().any(
        |e| matches!(e, UiElement::Frame { fill, rect, .. } if *fill == red && rect.w == DOT)
    ));
}
