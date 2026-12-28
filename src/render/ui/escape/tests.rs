use super::pages::*;
use super::*;
use StarstrataInput as I;

fn menu() -> EscapeMenu {
    menu_with(&[], "")
}

const SETTINGS: ViewSettings = ViewSettings {
    start_zoom: 100,
    menu_size: 100,
    slow_on_alert: true,
};

fn view(start_zoom: u32, menu_size: u32) -> EscapeEffect {
    EscapeEffect::View(ViewSettings {
        start_zoom,
        menu_size,
        slow_on_alert: true,
    })
}

fn menu_with(saves: &[&str], name: &str) -> EscapeMenu {
    EscapeMenu::open(
        SETTINGS,
        vec!["Moving".into(), "  W A S D  Walk".into()],
        saves.iter().map(|s| s.to_string()).collect(),
        name.to_string(),
    )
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
    rows.iter().map(|r| r.to_string()).collect()
}

fn dimmed(menu: &EscapeMenu) -> Vec<bool> {
    let UiElement::Menu { dimmed, .. } = menu.element(800, 600) else {
        panic!("a menu");
    };
    dimmed
}

fn type_text(menu: &mut EscapeMenu, text: &str) {
    for c in text.chars() {
        menu.handle(I::TextChar(c));
    }
}

#[test]
fn opens_on_resume_and_esc_or_resume_closes_it() {
    let mut m = menu();
    assert_eq!(m.page, EscapePage::Main);
    assert_eq!(rows(&m), MAIN_ROWS.map(String::from).to_vec());
    assert_eq!(dimmed(&m), vec![false; 6]);
    assert_eq!(m.handle(I::Confirm), EscapeEffect::Resume);
    assert_eq!(menu().handle(I::Back), EscapeEffect::Resume);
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
    assert_eq!(m.handle(I::Right), view(125, 100));
    assert_eq!(m.handle(I::Left), view(100, 100));
    assert_eq!(pick(&mut m, SETTINGS_CLOSER), view(125, 100));
    assert_eq!(pick(&mut m, SETTINGS_WIDER), view(100, 100));
    assert_eq!(rows(&m)[0], "Start zoom\t100%");
    m.view.start_zoom = 300;
    assert_eq!(m.handle(I::Right), EscapeEffect::None, "stops at the most");
    m.view.start_zoom = 50;
    assert_eq!(m.handle(I::Left), EscapeEffect::None, "stops at the fewest");
    assert_eq!(pick(&mut m, SETTINGS_BACK), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
}

#[test]
fn settings_change_the_menus_size_within_range() {
    let mut m = menu();
    pick(&mut m, ROW_SETTINGS);
    assert_eq!(pick(&mut m, SETTINGS_LARGER), view(100, 110));
    assert_eq!(m.handle(I::Left), view(100, 100), "on the menus' rows");
    assert_eq!(pick(&mut m, SETTINGS_SMALLER), view(100, 90));
    assert_eq!(rows(&m)[SETTINGS_MENUS], "Menu size\t90%");
    m.view.menu_size = 200;
    assert_eq!(pick(&mut m, SETTINGS_LARGER), EscapeEffect::None);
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
fn save_types_a_name_and_saves_it() {
    let mut m = menu();
    pick(&mut m, ROW_SAVE);
    assert_eq!(m.page, EscapePage::SaveName);
    assert!(m.wants_text());
    assert_eq!(dimmed(&m), vec![false, true, false], "no name, no Save");
    type_text(&mut m, " My base!x");
    m.handle(I::TextBackspace);
    assert_eq!(m.name, "My base", "no leading space or '!'");
    assert_eq!(rows(&m)[0], "Name: My base_");
    assert_eq!(dimmed(&m), vec![false, false, false]);
    // Typed letters never move the selection or act.
    assert_eq!(m.menu.selected, 1);
    assert_eq!(
        m.handle(I::Confirm),
        EscapeEffect::Save {
            name: "My base".into(),
            then_quit: false
        }
    );
}

#[test]
fn a_trailing_space_is_trimmed_and_names_stop_at_the_limit() {
    let mut m = menu();
    pick(&mut m, ROW_SAVE);
    type_text(&mut m, &"x".repeat(40));
    assert_eq!(m.name.len(), 32);
    m.name = "base ".into();
    assert_eq!(
        pick(&mut m, 0),
        EscapeEffect::Save {
            name: "base".into(),
            then_quit: false
        },
        "Enter on the field saves too"
    );
}

#[test]
fn a_taken_name_asks_before_overwriting() {
    let mut m = menu_with(&["base"], "base");
    pick(&mut m, ROW_SAVE);
    assert_eq!(m.handle(I::Confirm), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::ConfirmOverwrite);
    assert_eq!(rows(&m), vec!["Overwrite", "Cancel"]);
    assert_eq!(m.menu.selected, 1, "starts on Cancel");
    assert_eq!(m.handle(I::Confirm), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::SaveName, "Cancel goes back to the name");
    m.handle(I::Confirm);
    assert_eq!(
        pick(&mut m, 0),
        EscapeEffect::Save {
            name: "base".into(),
            then_quit: false
        }
    );
}

#[test]
fn save_and_quit_saves_then_quits_and_esc_goes_back_to_the_question() {
    let mut m = menu_with(&[], "run");
    pick(&mut m, ROW_EXIT);
    pick(&mut m, ROW_SAVE_AND_QUIT);
    assert_eq!(m.page, EscapePage::SaveName);
    assert_eq!(m.handle(I::Back), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::ConfirmExit);
    pick(&mut m, ROW_SAVE_AND_QUIT);
    assert_eq!(
        m.handle(I::Confirm),
        EscapeEffect::Save {
            name: "run".into(),
            then_quit: true
        }
    );
}

#[test]
fn load_lists_the_saves_and_asks_first() {
    let mut m = menu_with(&["newest", "older"], "");
    pick(&mut m, ROW_LOAD);
    assert_eq!(m.page, EscapePage::LoadList);
    assert!(!m.wants_text());
    assert_eq!(rows(&m), vec!["newest", "older", "Back"]);
    assert_eq!(pick(&mut m, 1), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::ConfirmLoad);
    assert_eq!(m.menu.selected, 1, "starts on Cancel");
    let UiElement::Menu { title, .. } = m.element(800, 600) else {
        panic!("a menu");
    };
    assert_eq!(title, "Load \"older\"? Unsaved progress will be lost");
    assert_eq!(m.handle(I::Back), EscapeEffect::None);
    assert_eq!((m.page, m.menu.selected), (EscapePage::LoadList, 1));
    pick(&mut m, 1);
    assert_eq!(pick(&mut m, 0), EscapeEffect::Load("older".into()));
}

#[test]
fn with_no_saves_the_load_page_says_so() {
    let mut m = menu();
    pick(&mut m, ROW_LOAD);
    assert_eq!(rows(&m), vec!["No saves yet", "Back"]);
    assert_eq!(dimmed(&m), vec![true, false]);
    assert_eq!(pick(&mut m, 0), EscapeEffect::None);
    assert_eq!(pick(&mut m, 1), EscapeEffect::None);
    assert_eq!(m.page, EscapePage::Main);
    assert_eq!(m.menu.selected, ROW_LOAD);
}
