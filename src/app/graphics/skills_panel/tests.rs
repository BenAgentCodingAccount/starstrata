//! Tests of the skills panel: whose skills it shows, possessed and in the
//! free camera, the row of names with several selected, and its tab.

use super::*;
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::ui::{chooser_rects, skills_tab_rect};

const W: u32 = 1200;
const H: u32 = 800;

fn setup() -> (GameEngine, RenderBackend, WinitInputHandler, UiState) {
    let engine = GameEngine::new_demo_scene();
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    backend.resize(W, H).unwrap();
    let handler = WinitInputHandler {
        window_size: (W, H),
        ..Default::default()
    };
    (engine, backend, handler, UiState::default())
}

fn left(x: i32, y: i32) -> StarstrataInput {
    StarstrataInput::MouseLeft { x, y }
}

#[test]
fn possessed_it_shows_them_and_its_tab_opens_it() {
    let (mut engine, backend, handler, mut ui) = setup();
    let view = view(&engine, &ui);
    assert_eq!(view.people.len(), 1);
    assert_eq!(view.sheet.map(|s| s.id), engine.player_id());
    let tab = skills_tab_rect((W, H));
    let at = left(tab.x + 4, tab.y + 4);
    assert!(click(at, &mut engine, &backend, &handler, &mut ui));
    assert!(ui.skills.open);
    assert!(click(at, &mut engine, &backend, &handler, &mut ui));
    assert!(!ui.skills.open, "a second click closes it");
}

#[test]
fn free_with_several_selected_a_name_picks_whose_sheet() {
    let (mut engine, backend, handler, mut ui) = setup();
    engine.release_player();
    let ids: Vec<u64> = engine.roster().iter().map(|p| p.id).take(3).collect();
    assert_eq!(ids.len(), 3);
    for (i, &id) in ids.iter().enumerate() {
        ui.selection.click(Some(id), i > 0);
    }
    assert_eq!(view(&engine, &ui).people.len(), 3);
    assert_eq!(view(&engine, &ui).sheet.map(|s| s.id), Some(ids[0]));
    // Closed, a click there is not its own; the tab is only for the possessed.
    let tab = skills_tab_rect((W, H));
    assert!(!click(
        left(tab.x + 4, tab.y + 4),
        &mut engine,
        &backend,
        &handler,
        &mut ui
    ));
    ui.skills.toggle();
    let names = chooser_rects(&view(&engine, &ui), (W, H));
    let (id, r) = names[2];
    assert!(click(
        left(r.x + 3, r.y + 3),
        &mut engine,
        &backend,
        &handler,
        &mut ui
    ));
    assert_eq!(view(&engine, &ui).sheet.map(|s| s.id), Some(id));
    // One selected: their sheet, no row of names.
    ui.selection.click(Some(ids[1]), false);
    let one = view(&engine, &ui);
    assert!(!one.chooses());
    assert_eq!(one.sheet.map(|s| s.id), Some(ids[1]));
    // Nobody: the panel says to select someone.
    ui.selection.click(None, false);
    assert_eq!(view(&engine, &ui).sheet, None);
}

#[test]
fn a_part_is_ordered_in_and_a_heart_only_once_sure() {
    use starstrata::game::medical::{MedicalOrder, Organ};
    use starstrata::game::world::Position;
    let (mut engine, backend, handler, mut ui) = setup();
    let me = engine.player().unwrap();
    let id = engine.player_id().unwrap();
    let at = *engine.ecs.get::<Position>(me).unwrap();
    let arm = engine.defs().new_item(158, 1);
    engine.spawn_with_id((at, arm));
    ui.skills.show_surgery(id);
    let mut hit = |engine: &mut GameEngine, spot: SurgerySpot| {
        let shown = view(engine, &ui);
        let mut all = (0..W as i32).flat_map(|x| (0..H as i32).map(move |y| (x, y)));
        let found = all.find(|&at| surgery_at(&shown, (W, H), at) == Some(spot));
        let (x, y) = found.unwrap_or_else(|| panic!("{spot:?} is there"));
        assert!(click(left(x, y), engine, &backend, &handler, &mut ui));
    };
    let orders = |engine: &GameEngine| {
        let sheet = engine.body_sheet(id).unwrap();
        sheet.orders.iter().map(|o| o.order).collect::<Vec<_>>()
    };
    hit(&mut engine, SurgerySpot::Extract(Organ::Heart));
    assert_eq!(orders(&engine), [], "asked first");
    hit(&mut engine, SurgerySpot::Extract(Organ::Heart));
    assert_eq!(orders(&engine), [MedicalOrder::Extract(Organ::Heart)]);
    hit(&mut engine, SurgerySpot::Cancel(0));
    hit(&mut engine, SurgerySpot::Pick(Organ::LeftArm));
    let item = engine.part_choices(id, Organ::LeftArm)[0].item;
    hit(&mut engine, SurgerySpot::Take(item));
    let organ = Organ::LeftArm;
    assert_eq!(orders(&engine), [MedicalOrder::Install { organ, item }]);
}

#[test]
fn possessed_they_feel_their_wounds_and_an_analyzer_gives_the_numbers() {
    use starstrata::game::medical::{Body, BodyPart};
    use starstrata::render::ui::{health_at, HealthSpot};
    let (mut engine, backend, handler, mut ui) = setup();
    let me = engine.player().unwrap();
    let id = engine.player_id().unwrap();
    engine.ecs.get_mut::<Body>(me).unwrap().parts[2].brute = 2300;
    ui.skills.open = true;
    ui.skills.page = Page::Health;
    let said = |engine: &GameEngine, ui: &UiState| {
        let all = skills_elements(&view(engine, ui), (W, H), None);
        let words = all.iter().filter_map(|e| e.text().map(str::to_string));
        words.collect::<Vec<_>>().join("; ")
    };
    let felt = said(&engine, &ui);
    assert!(felt.contains("ruised"), "{felt}");
    assert!(!felt.contains('%') && !felt.contains("23"), "{felt}");
    // A click on a part aims treatment there.
    let shown = view(&engine, &ui);
    let mut all = (0..W as i32).flat_map(|x| (0..H as i32).map(move |y| (x, y)));
    let leg = Some(HealthSpot::Aim(BodyPart::LeftLeg));
    let (x, y) = all
        .find(|&at| health_at(&shown, (W, H), at) == leg)
        .unwrap();
    assert!(click(left(x, y), &mut engine, &backend, &handler, &mut ui));
    assert_eq!(ui.target, BodyPart::LeftLeg);
    ui.skills.show_scan(id);
    let read = said(&engine, &ui);
    assert!(
        read.contains("23 brute") && read.contains("Heart"),
        "{read}"
    );
    // The command view always knows.
    ui.skills.scanned = None;
    assert!(!said(&engine, &ui).contains("23 brute"));
    engine.release_player();
    ui.selection.click(Some(id), false);
    assert!(said(&engine, &ui).contains("23 brute"));
}
