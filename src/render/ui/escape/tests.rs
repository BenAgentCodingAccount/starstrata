use super::*;
use StarstrataInput as I;

fn menu() -> EscapeMenu {
    EscapeMenu::open(12, vec!["Moving".into(), "  W A S D  Walk".into()])
}

/// Select `row` and press Enter.
fn pick(menu: &mut EscapeMenu, row: usize) -> EscapeEffect {
    menu.menu.selected = row;
    menu.handle(I::Confirm)
}

fn rows(menu: &EscapeMenu) -> Vec<String> {
    let UiElement::Menu { rows, .. } = menu.element(800, 600) else {
        panic!("a menu");
    };
    rows
}

#[test]
fn opens_on_resume_and_esc_or_resume_closes_it() {
    let mut m = menu();
    assert_eq!(m.page, EscapePage::Main);
    assert_eq!(rows(&m), MAIN_ROWS.map(String::from).to_vec());
    assert_eq!(m.handle(I::Confirm), EscapeEffect::Resume);
    assert_eq!(menu().handle(I::Back), EscapeEffect::Resume);
}

#[test]
fn save_and_load_are_dimmed_and_do_nothing_yet() {
    let mut m = menu();
    assert_eq!(pick(&mut m, 1), EscapeEffect::None);
    assert_eq!(pick(&mut m, 2), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
    let UiElement::Menu { dimmed, .. } = m.element(800, 600) else {
        panic!("a menu");
    };
    assert_eq!(dimmed, vec![false, true, true, false, false, false]);
}

#[test]
fn help_lists_the_lines_then_back_and_esc_returns_to_help_row() {
    let mut m = menu();
    pick(&mut m, ROW_HELP);
    assert_eq!(m.page, EscapePage::Help);
    assert_eq!(rows(&m), vec!["Moving", "  W A S D  Walk", "Back"]);
    assert_eq!(m.menu.selected, 2, "starts on Back");
    assert_eq!(pick(&mut m, 0), EscapeEffect::None, "a line does nothing");
    assert_eq!(m.page, EscapePage::Help);
    assert_eq!(m.handle(I::Back), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
    assert_eq!(m.menu.selected, ROW_HELP);
}

#[test]
fn settings_change_the_start_zoom_within_range() {
    let mut m = menu();
    pick(&mut m, ROW_SETTINGS);
    assert_eq!(m.page, EscapePage::Settings);
    assert_eq!(m.handle(I::Right), EscapeEffect::StartTiles(13));
    assert_eq!(m.handle(I::Left), EscapeEffect::StartTiles(12));
    assert_eq!(pick(&mut m, SETTINGS_CLOSER), EscapeEffect::StartTiles(11));
    assert_eq!(pick(&mut m, SETTINGS_WIDER), EscapeEffect::StartTiles(12));
    assert_eq!(rows(&m)[0], "Start zoom: 12 tiles each way");
    m.start_tiles = START_TILES_MAX;
    assert_eq!(m.handle(I::Right), EscapeEffect::None, "stops at the most");
    m.start_tiles = START_TILES_MIN;
    assert_eq!(m.handle(I::Left), EscapeEffect::None, "stops at the fewest");
    assert_eq!(pick(&mut m, SETTINGS_BACK), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
}

#[test]
fn exit_asks_first_starting_on_cancel() {
    let mut m = menu();
    pick(&mut m, ROW_EXIT);
    assert_eq!(m.page, EscapePage::ConfirmExit);
    assert_eq!(m.menu.selected, ROW_CANCEL, "Enter alone does not quit");
    assert_eq!(m.handle(I::Confirm), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
    pick(&mut m, ROW_EXIT);
    assert_eq!(
        pick(&mut m, 0),
        EscapeEffect::None,
        "Save and quit is dimmed"
    );
    assert_eq!(pick(&mut m, ROW_QUIT), EscapeEffect::Quit);
}

#[test]
fn esc_on_the_exit_question_goes_back_not_out() {
    let mut m = menu();
    pick(&mut m, ROW_EXIT);
    assert_eq!(m.handle(I::Back), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
    assert_eq!(m.menu.selected, ROW_EXIT);
}

#[test]
fn the_controls_page_shrinks_to_fit_short_windows() {
    assert_eq!(help_size(31, 1000), 1500, "full size when it fits");
    let small = help_size(31, 600);
    assert!((900..1500).contains(&small), "{small}");
    assert_eq!(help_size(31, 100), 900, "never under 9 px");
}
