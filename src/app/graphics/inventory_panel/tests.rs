//! The inventory panel in the window: the tab opens and collapses it,
//! clicks on it act and a click off it collapses it, its title bar drags
//! it, and keys reach it only while its popup is open.

use starstrata::game::equipment::EquipSlot;
use starstrata::game::GameEngine;
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::ui::{tab_rect, InventoryView, Layout, Rect, Spot};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{click, follow_mouse, key};
use crate::app::graphics::state::UiState;
use crate::app::winit_input::WinitInputHandler;

struct World {
    engine: GameEngine,
    backend: RenderBackend,
    handler: WinitInputHandler,
    ui: UiState,
}

impl World {
    fn new() -> Self {
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        // A window-sized framebuffer, not the terminal's 80 x 24.
        backend.resize(1280, 720).unwrap();
        // Window pixels are framebuffer pixels.
        let handler = WinitInputHandler {
            window_size: (backend.width(), backend.height()),
            ..Default::default()
        };
        Self {
            engine: GameEngine::new_demo_scene(),
            backend,
            handler,
            ui: UiState::default(),
        }
    }

    fn win(&self) -> (u32, u32) {
        (self.backend.width(), self.backend.height())
    }

    fn layout(&self) -> Layout {
        let view = InventoryView::of_player(&self.engine, &self.ui.inventory.screen.open).unwrap();
        self.ui.inventory.screen.layout(&view, self.win())
    }

    /// Click at framebuffer pixel `at`; `true` when the panel took it.
    fn click(&mut self, at: (i32, i32), right: bool) -> bool {
        let (x, y) = at;
        let input = if right {
            StarstrataInput::MouseRight { x, y }
        } else {
            StarstrataInput::MouseLeft { x, y }
        };
        self.handler.left_down = !right;
        click(
            input,
            (x as f32, y as f32),
            &mut self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        )
    }

    /// Move the mouse to `at` and let the panel follow it.
    fn point(&mut self, at: (i32, i32)) {
        self.handler.cursor = Some((f64::from(at.0), f64::from(at.1)));
        self.handler.cursor_moved = true;
        follow_mouse(&self.engine, &mut self.backend, &self.handler, &mut self.ui);
    }
}

fn centre(r: Rect) -> (i32, i32) {
    (r.x + r.w as i32 / 2, r.y + r.h as i32 / 2)
}

#[test]
fn it_starts_collapsed_and_the_tab_opens_and_collapses_it() {
    let mut w = World::new();
    assert!(!w.ui.inventory.expanded, "collapsed by default");
    let tab = centre(tab_rect(w.win()));
    assert!(w.click(tab, false));
    assert!(w.ui.inventory.expanded);
    assert!(w.click(tab, false));
    assert!(!w.ui.inventory.expanded);
}

#[test]
fn a_click_on_a_slot_queues_its_move_and_the_panel_stays_open() {
    let mut w = World::new();
    w.ui.inventory.expanded = true;
    let r = w.layout().rect_of(Spot::Slot(EquipSlot::Jumpsuit)).unwrap();
    assert!(w.click((r.x + 5, r.y + 5), false));
    assert!(w.ui.inventory.expanded);
    w.engine.tick();
    let player = w.engine.player().unwrap();
    assert!(w
        .engine
        .equipment_of(player)
        .iter()
        .any(|s| s.slot == EquipSlot::LeftHand && s.item.name == "Grey Jumpsuit"));
}

#[test]
fn a_click_off_the_open_panel_collapses_it_and_goes_no_further() {
    for right in [false, true] {
        let mut w = World::new();
        w.ui.inventory.expanded = true;
        let panel = w.layout().panel;
        let off = (panel.right() + 20, 10);
        assert!(w.click(off, right), "the click is used up");
        assert!(!w.ui.inventory.expanded, "collapsed (right: {right})");
        assert!(!w.click(off, right), "the next click is the world's");
        let inside = (panel.x + 40, panel.y + 80);
        assert!(!w.click(inside, false), "a collapsed panel takes no clicks");
    }
}

#[test]
fn a_click_on_the_health_doll_leaves_the_panel_open() {
    let mut w = World::new();
    w.ui.inventory.expanded = true;
    let win = w.win();
    let doll = (0..win.1 as i32)
        .flat_map(|y| (0..win.0 as i32).map(move |x| (x, y)))
        .find(|&at| starstrata::render::health_hud::part_at(win, at).is_some())
        .expect("the doll is on screen");
    assert!(!w.click(doll, true), "the doll's, not the panel's");
    assert!(w.ui.inventory.expanded);
}

#[test]
fn dragging_the_title_bar_moves_the_panel_until_the_button_is_released() {
    let mut w = World::new();
    w.ui.inventory.expanded = true;
    let start = w.layout().panel;
    let grab = (start.x + 30, start.y + 6);
    assert!(w.click(grab, false));
    w.point((grab.0 + 100, grab.1 - 50));
    let moved = w.layout().panel;
    assert_eq!((moved.x, moved.y), (start.x + 100, start.y - 50));
    w.handler.left_down = false;
    w.point((grab.0 + 300, grab.1 - 50));
    assert_eq!(w.layout().panel, moved, "released: it stays put");
    w.ui.inventory.toggle();
    w.ui.inventory.toggle();
    assert_eq!(w.layout().panel, moved, "it reopens where it was left");
}

#[test]
fn keys_reach_the_panel_only_through_its_popup() {
    let mut w = World::new();
    w.ui.inventory.expanded = true;
    assert!(!w.ui.inventory.popup_open());
    let r = w.layout().rect_of(Spot::Slot(EquipSlot::Jumpsuit)).unwrap();
    assert!(w.click(centre(r), true), "right click opens the item menu");
    assert!(w.ui.inventory.popup_open());
    key(
        StarstrataInput::Back,
        &mut w.engine,
        &mut w.backend,
        &mut w.handler,
        &mut w.ui,
    );
    assert!(!w.ui.inventory.popup_open(), "Esc closes the menu");
    assert!(w.ui.inventory.expanded, "and the panel stays open");
}

#[test]
fn a_click_off_with_the_item_menu_open_collapses_the_whole_panel() {
    let mut w = World::new();
    w.ui.inventory.expanded = true;
    let r = w.layout().rect_of(Spot::Slot(EquipSlot::Jumpsuit)).unwrap();
    assert!(w.click(centre(r), true), "right click opens the item menu");
    assert!(w.ui.inventory.popup_open());
    let corner = (w.win().0 as i32 - 4, 4);
    assert!(w.click(corner, false));
    assert!(!w.ui.inventory.expanded && !w.ui.inventory.popup_open());
}

#[test]
fn the_tab_always_draws_and_the_panel_only_while_open() {
    let mut w = World::new();
    let collapsed =
        w.ui.inventory
            .elements(&w.engine, &mut w.backend, None)
            .len();
    assert_eq!(collapsed, 4, "the tab's box, label, key and its box");
    w.ui.inventory.expanded = true;
    let open =
        w.ui.inventory
            .elements(&w.engine, &mut w.backend, None)
            .len();
    assert!(open > collapsed);
}

/// A box on the floor at `(x, y)`, its `PersistId`.
fn floor_box(w: &mut World, x: u16, y: u16) -> u64 {
    let item = w.engine.defs().new_item(19, 1);
    w.engine
        .spawn_with_id((starstrata::game::world::Position::primary(x, y), item));
    w.engine.look_at(x, y).unwrap().items[0].id
}

#[test]
fn opening_a_box_in_reach_shows_its_pane_and_one_out_of_reach_closes() {
    let mut w = World::new();
    let at = w.engine.player_position().unwrap();
    let near = floor_box(&mut w, at.x, at.y + 1);
    let far = floor_box(&mut w, at.x + 5, at.y);
    w.ui.inventory.open_container(near);
    w.ui.inventory.open_container(far);
    assert!(w.ui.inventory.expanded, "opening shows the panel");
    w.ui.inventory.prune(&w.engine);
    assert_eq!(w.ui.inventory.screen.open.opened, vec![near]);
    let view = InventoryView::of_player(&w.engine, &w.ui.inventory.screen.open).unwrap();
    let pane = view.pane(near).expect("its pane");
    assert!(pane.nearby);
    assert_eq!(pane.name, "Box (nearby)");
}
