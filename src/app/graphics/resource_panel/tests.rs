//! Tests of the readout in the window: when it shows, its clicks, the
//! settings it writes, and that none of it touches the game.

use super::*;
use starstrata::game::grid::GridId;
use starstrata::game::view::ResourceGroup;
use starstrata::game::world::{PersistId, Position};
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::ui::{menu_rows, readout_rect, readout_rows};

const W: u32 = 1200;
const H: u32 = 800;
const STEEL: u16 = 4;

struct Window {
    engine: GameEngine,
    backend: RenderBackend,
    handler: WinitInputHandler,
    ui: UiState,
    _dir: tempfile::TempDir,
}

impl Window {
    /// The demo in the free camera, counting all that is owned.
    fn new() -> Self {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(W, H).unwrap();
        let handler = WinitInputHandler {
            window_size: (W, H),
            ..Default::default()
        };
        let dir = tempfile::tempdir().unwrap();
        let mut ui = UiState {
            options_path: dir.path().join("starstrata.toml"),
            ..UiState::default()
        };
        ui.resources.prefs.count_owned = true;
        refresh(&engine, &backend, &mut ui);
        Self {
            engine,
            backend,
            handler,
            ui,
            _dir: dir,
        }
    }

    fn click(&mut self, (x, y): (i32, i32)) -> bool {
        click(
            StarstrataInput::MouseLeft { x, y },
            &mut self.engine,
            &mut self.backend,
            &self.handler,
            &mut self.ui,
        )
    }

    /// The middle of the menu's row `row`.
    fn menu_row(&self, row: ResourceMenuRow) -> (i32, i32) {
        let (tally, menu) = (self.ui.resources.tally.get(), &self.ui.resources.menu);
        assert!(
            menu_rows(tally, menu).contains(&row)
                || matches!(row, ResourceMenuRow::Check(_) | ResourceMenuRow::Close)
        );
        let all = (0..H as i32).flat_map(|y| (0..W as i32).step_by(8).map(move |x| (x, y)));
        let mut hits = all.filter(|&at| menu_hit(tally, menu, at) == Some(row));
        hits.next().expect("on the menu")
    }

    fn item_row(&self, item: u16) -> Option<(i32, i32)> {
        let bottom = bottom(&self.engine, &self.backend, &self.ui);
        let (tally, prefs) = (self.ui.resources.tally.get(), &self.ui.resources.prefs);
        let r = readout_rect(tally, prefs, bottom, ReadoutRow::Item(item))?;
        Some((r.x + 5, r.y + 5))
    }
}

#[test]
fn it_shows_in_the_free_camera_and_possessed_only_when_asked() {
    let mut w = Window::new();
    let drawn = |w: &Window| !elements(&w.engine, &w.backend, &w.handler, &w.ui).is_empty();
    assert!(drawn(&w));
    w.ui.view.debug_overlay = true;
    assert!(!drawn(&w), "the F3 text is there");
    w.ui.view.debug_overlay = false;
    let who = w.engine.first_person().unwrap();
    w.engine.set_player(who);
    assert!(!drawn(&w));
    assert!(!w.click((30, 30)), "the click is the world's");
    w.ui.resources.prefs.show_possessed = true;
    assert!(drawn(&w));
}

#[test]
fn the_menus_choices_change_the_rows_and_the_options_file_not_the_game() {
    let mut w = Window::new();
    let hash = w.engine.canonical_hash();
    assert!(w.click((30, 30)), "the header");
    assert!(w.ui.resources.menu.open);
    assert!(w.item_row(STEEL).is_some());
    let materials = ResourceGroup::Materials;
    let check = w.menu_row(ResourceMenuRow::Check(materials));
    assert!(w.click(check));
    assert!(w.item_row(STEEL).is_none(), "its category is hidden");
    assert!(w.click(check));
    let name = w.menu_row(ResourceMenuRow::Category(materials));
    assert!(w.click(name));
    let steel = w.menu_row(ResourceMenuRow::Item(STEEL));
    assert!(w.click(steel) && w.click(steel));
    assert!(w.item_row(STEEL).is_none(), "pinned, then hidden");
    let saved = Options::load_from(&w.ui.options_path).unwrap().resources;
    assert_eq!(saved, w.ui.resources.prefs);
    assert!(saved.hidden_items.contains(&STEEL));
    assert_eq!(w.engine.canonical_hash(), hash);
    let title = w.menu_row(ResourceMenuRow::Close);
    assert!(w.click(title));
    assert!(!w.ui.resources.menu.open);
}

#[test]
fn a_click_on_a_category_lists_its_kinds_or_makes_them_one_line() {
    let mut w = Window::new();
    let click_group = |w: &mut Window, group| {
        let low = bottom(&w.engine, &w.backend, &w.ui);
        let (tally, prefs) = (w.ui.resources.tally.get(), &w.ui.resources.prefs);
        let r = readout_rect(tally, prefs, low, ReadoutRow::Category(group)).unwrap();
        assert!(w.click(r.centre()));
    };
    let medical = |w: &Window| {
        let ResourcePanel { prefs, tally, .. } = &w.ui.resources;
        let rows = readout_rows(tally.get(), prefs);
        let kinds = tally
            .get()
            .iter()
            .find(|c| c.group == ResourceGroup::Medical);
        let kinds = &kinds.unwrap().rows;
        let is_medical =
            |r: &ReadoutRow| matches!(r, ReadoutRow::Item(i) if kinds.iter().any(|k| k.item == *i));
        rows.iter().filter(|r| is_medical(r)).count()
    };
    assert_eq!(medical(&w), 0, "one line to start with");
    click_group(&mut w, ResourceGroup::Medical);
    assert!(medical(&w) > 1);
    let saved = Options::load_from(&w.ui.options_path).unwrap().resources;
    assert!(saved.lists(ResourceGroup::Medical));
    click_group(&mut w, ResourceGroup::Medical);
    assert_eq!(medical(&w), 0);
}

#[test]
fn a_row_points_the_view_at_the_nearest_stack() {
    let mut w = Window::new();
    // Every steel sheet but one on the lower deck gone.
    let steel: Vec<_> = {
        let world = &mut w.engine.ecs;
        let mut q = world.query::<(bevy_ecs::entity::Entity, &starstrata::game::world::Item)>();
        q.iter(world)
            .filter(|(_, i)| i.item_type_id == STEEL)
            .map(|(e, _)| e)
            .collect()
    };
    for &e in &steel {
        w.engine
            .ecs
            .get_mut::<starstrata::game::world::Item>(e)
            .unwrap()
            .item_type_id = 1;
    }
    let at = Position::new(GridId::PRIMARY, 110, 84, -1);
    let item = w.engine.defs().new_item(STEEL, 3);
    w.engine.spawn_with_id((at, item));
    w.ui.resources.tally.forget();
    refresh(&w.engine, &w.backend, &mut w.ui);
    assert_eq!(w.engine.view_z(), 0);
    let row = w.item_row(STEEL).unwrap();
    assert!(w.click(row));
    assert_eq!((w.engine.view_grid().id, w.engine.view_z()), (at.grid, -1));
    assert!(w.engine.ecs.get::<PersistId>(steel[0]).is_some());
}

#[test]
fn the_readout_stays_above_the_bar() {
    let mut w = Window::new();
    w.ui.resources.prefs.count_owned = true;
    let (tally, prefs) = (w.ui.resources.tally.get(), &w.ui.resources.prefs);
    let bar = super::super::rts_bar::top(&w.engine, &w.backend, &w.ui).unwrap();
    let low = bottom(&w.engine, &w.backend, &w.ui);
    assert!(low < bar);
    for row in readout_rows(tally, prefs) {
        if let Some(r) = readout_rect(tally, prefs, low, row) {
            assert!(r.bottom() <= low as i32);
        }
    }
}
