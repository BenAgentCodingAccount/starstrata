//! Tests of the shared parts: boxes inside the window they belong to.

use super::*;

#[test]
fn the_close_button_is_in_the_title_bar() {
    let r = Rect::new(100, 50, 400, 300);
    let (bar, close) = (title_bar(r), close_button(r));
    assert!(bar.contains(close.x, close.y));
    assert!(bar.contains(close.right() - 1, close.bottom() - 1));
    let drawn = titled_window(r, crate::render::ui::Dept::Crew, "Skills", None);
    assert!(drawn.iter().any(|e| e.text() == Some("SKILLS")));
}

#[test]
fn a_bar_fills_in_proportion_and_never_past_its_end() {
    let r = Rect::new(0, 0, 102, 10);
    let filled = |done, total| match bar(r, (done, total), theme::GOOD).get(1) {
        Some(UiElement::Panel { w, .. }) => *w,
        _ => 0,
    };
    assert_eq!(filled(0, 10), 0);
    assert_eq!(filled(5, 10), 50);
    assert_eq!(filled(30, 10), 100);
    assert_eq!(filled(0, 0), 0);
}

#[test]
fn a_tooltip_stays_in_the_window() {
    let tip = Tooltip {
        title: "Medical items".into(),
        rows: vec![("Gauze".into(), "12".into()), ("Suture".into(), "3".into())],
        note: "Click to list them".into(),
    };
    let win = (800, 600);
    for at in [(0, 0), (790, 590)] {
        let drawn = tip.elements(at, win);
        let UiElement::Frame { rect, .. } = &drawn[0] else {
            panic!("its box first");
        };
        assert!(rect.x >= 0 && rect.y >= 0);
        assert!(rect.right() <= 800 && rect.bottom() <= 600);
        let texts: Vec<_> = drawn.iter().filter_map(|e| e.text()).collect();
        assert_eq!(
            texts,
            [
                "Medical items",
                "Gauze",
                "12",
                "Suture",
                "3",
                "Click to list them"
            ]
        );
    }
}

#[test]
fn a_long_tooltip_goes_on_in_more_columns() {
    let row = |i: usize| (format!("Pill {i}").into(), "1".into());
    let tip = |count| Tooltip {
        title: "Medical items".into(),
        rows: (0..count).map(row).collect(),
        note: String::new(),
    };
    let xs = |count| {
        let drawn = tip(count).elements((0, 0), (1280, 720));
        let names = drawn.iter().filter_map(|e| match e {
            UiElement::Label { rect, text, .. } if text.starts_with("Pill") => Some(rect.x),
            _ => None,
        });
        let mut xs: Vec<i32> = names.collect();
        assert_eq!(xs.len(), count, "every row");
        xs.dedup();
        xs.len()
    };
    assert_eq!((xs(3), xs(20), xs(47)), (1, 1, 3));
}
