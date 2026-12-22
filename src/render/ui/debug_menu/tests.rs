//! Tests of the debug menu's layout and words.

use super::*;

const WIN: (u32, u32) = (1280, 800);

fn texts(view: &DebugMenuView) -> Vec<String> {
    debug_menu_elements(view, WIN, None)
        .into_iter()
        .filter_map(|e| match e {
            UiElement::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn every_tool_has_a_row_of_its_own_inside_the_menu() {
    for win in [WIN, (800, 600), (200, 100)] {
        let menu = debug_menu_rect(win);
        let rows = debug_menu_rows(win);
        assert_eq!(
            rows.len(),
            DebugTool::VIEWS.len() + DebugTool::ACTIONS.len()
        );
        for (i, (tool, r)) in rows.iter().enumerate() {
            assert_eq!(debug_tool_at(win, (r.x + 2, r.y + 2)), Some(*tool));
            assert!(menu.contains(r.x, r.y));
            assert!(menu.contains(r.right() - 1, r.y + r.h as i32 - 1));
            assert!(i == 0 || rows[i - 1].1.y + rows[i - 1].1.h as i32 <= r.y);
        }
    }
}

#[test]
fn a_rows_words_fit_beside_its_key() {
    for tool in DebugTool::VIEWS.into_iter().chain(DebugTool::ACTIONS) {
        let t = tool.text();
        assert!(!t.name.is_empty() && !t.about.is_empty(), "{tool:?}");
        assert!(t.about.len() <= 60, "{tool:?}: {}", t.about.len());
    }
}

#[test]
fn views_say_if_they_are_on_and_body_tools_ask_for_a_body() {
    let view = DebugMenuView {
        on: vec![DebugTool::Pressure],
        possessed: false,
    };
    let all = texts(&view);
    assert_eq!(all.iter().filter(|t| *t == "ON").count(), 1);
    assert_eq!(all.iter().filter(|t| *t == "off").count(), 5);
    let asks = |all: &[String]| all.iter().filter(|t| t.starts_with("Possess")).count();
    assert_eq!(asks(&all), 3);
    let possessed = DebugMenuView {
        possessed: true,
        ..view
    };
    assert_eq!(asks(&texts(&possessed)), 0);
}
