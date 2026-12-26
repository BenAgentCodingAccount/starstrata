//! The inventory as an always-there panel, not a screen on the stack: a
//! tab at the bottom-left opens and collapses it (key I too), and while
//! open the game goes on around it. Clicks on the panel, its popup or the
//! tab are its. While it is open, a left or right click on the world
//! collapses it and does nothing else (the next click acts); the health
//! doll keeps its clicks. Keys stay with the game
//! except while its item menu or quantity prompt is open. Dragging the
//! title bar moves it; it reopens where it was left until the game quits.
//!
//! The panel reuses the inventory screen's [`Screen`] impl for drawing and
//! clicks (`screens/inventory.rs`), so the window and its tests agree.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    clamp_origin, tab_elements, tab_rect, InventoryScreen, InventoryView, Layout, Rect, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::screens::{Cx, Outcome, Screen};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// The panel's state between frames.
#[derive(Default)]
pub(super) struct InventoryPanel {
    /// Open, else only the tab shows.
    pub expanded: bool,
    /// What the panel shows and where it is.
    pub screen: InventoryScreen,
    /// While its title bar is dragged: the grab point from the panel's
    /// top-left corner.
    drag: Option<(i32, i32)>,
}

impl InventoryPanel {
    /// Open it, or collapse it when open.
    pub fn toggle(&mut self) {
        if self.expanded {
            self.collapse();
        } else {
            self.expanded = true;
        }
    }

    /// Open the panel with a pane for container `id` (a box on the floor,
    /// a storage unit), after the panes already open.
    pub fn open_container(&mut self, id: u64) {
        self.expanded = true;
        let opened = &mut self.screen.open.opened;
        if !opened.contains(&id) {
            opened.push(id);
        }
    }

    /// Close the panes of containers that are no longer there or no longer
    /// in reach (opened ones the view no longer shows), so walking away
    /// closes them and coming back doesn't reopen them.
    pub fn prune(&mut self, engine: &GameEngine) {
        if self.screen.open.opened.is_empty() {
            return;
        }
        let Some(view) = InventoryView::of_player(engine, &self.screen.open) else {
            return;
        };
        self.screen.open.opened.retain(|&id| view.is_open(id));
    }

    /// Collapse to the tab, closing its popup.
    pub fn collapse(&mut self) {
        self.expanded = false;
        self.screen.popup = None;
        self.screen.hover = None;
        self.drag = None;
    }

    /// Whether its item menu or quantity prompt is open (keys go to it).
    pub fn popup_open(&self) -> bool {
        self.expanded && self.screen.popup.is_some()
    }

    /// Where the open panel's parts are now.
    fn layout(&self, engine: &GameEngine, backend: &RenderBackend) -> Option<Layout> {
        if !self.expanded {
            return None;
        }
        let view = InventoryView::of_player(engine, &self.screen.open)?;
        Some(self.screen.layout(&view, win(backend)))
    }

    /// The open panel's box.
    pub fn rect(&self, engine: &GameEngine, backend: &RenderBackend) -> Option<Rect> {
        self.layout(engine, backend).map(|l| l.panel)
    }

    /// Whether framebuffer pixel `fb` is on its popup, over everything.
    pub fn on_popup(
        &self,
        fb: (f32, f32),
        engine: &GameEngine,
        backend: &mut RenderBackend,
    ) -> bool {
        self.popup_open()
            && !matches!(
                Screen::hit(&self.screen, fb, engine, backend),
                MenuHit::Outside
            )
    }

    /// Whether framebuffer pixel `(fx, fy)` is on the tab or the open panel.
    pub fn covers(
        &self,
        (fx, fy): (f32, f32),
        engine: &GameEngine,
        backend: &RenderBackend,
    ) -> bool {
        if engine.player().is_none() {
            return false;
        }
        let (x, y) = (fx as i32, fy as i32);
        on_tab((x, y), engine, backend)
            || self
                .layout(engine, backend)
                .is_some_and(|l| l.panel.contains(x, y))
    }

    /// The tab, then the open panel with its popup last; nothing with nobody
    /// possessed.
    pub fn elements(
        &self,
        engine: &GameEngine,
        backend: &mut RenderBackend,
        cursor: Option<(f32, f32)>,
    ) -> Vec<UiElement> {
        if engine.player().is_none() {
            return Vec::new();
        }
        let w = win(backend);
        let on_tab = cursor.is_some_and(|(fx, fy)| tab_rect(w).contains(fx as i32, fy as i32));
        let mut out = match engine.piloting() {
            Some(_) => Vec::new(),
            None => tab_elements(w, self.expanded, on_tab),
        };
        if self.expanded {
            out.extend(Screen::elements(&self.screen, engine, backend));
        }
        out
    }
}

/// The window's size in framebuffer pixels.
fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// Whether the tab is at framebuffer pixel `(x, y)`; there is none at a
/// helm, whose display is there.
fn on_tab((x, y): (i32, i32), engine: &GameEngine, backend: &RenderBackend) -> bool {
    engine.piloting().is_none() && tab_rect(win(backend)).contains(x, y)
}

/// A click at framebuffer pixel `fb` with no screen open. Returns `true`
/// when the tab or the panel took it, or it collapsed the open panel
/// (else it is the world's).
pub(super) fn click(
    input: StarstrataInput,
    fb: (f32, f32),
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    let (x, y) = (fb.0 as i32, fb.1 as i32);
    let panel = &mut ui.inventory;
    if on_tab((x, y), engine, backend) {
        panel.toggle();
        return true;
    }
    let Some(layout) = panel.layout(engine, backend) else {
        return false;
    };
    let on_panel = layout.panel.contains(x, y);
    let on_popup = panel.on_popup(fb, engine, backend);
    if !on_panel && !on_popup {
        if starstrata::render::health_hud::part_at(win(backend), (x, y)).is_some() {
            return false;
        }
        panel.collapse();
        return true;
    }
    let left = matches!(input, StarstrataInput::MouseLeft { .. });
    if !panel.popup_open() && left && layout.on_title_bar(x, y) {
        panel.screen.origin = Some((layout.panel.x, layout.panel.y));
        panel.drag = Some((x - layout.panel.x, y - layout.panel.y));
        return true;
    }
    handle(input, Some(fb), engine, backend, handler, ui);
    true
}

/// A key while the panel's popup is open.
pub(super) fn key(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    handle(input, None, engine, backend, handler, ui);
}

/// Hand `input` to the panel's screen (taken out of `ui` while it acts,
/// as the stack does with its screens).
fn handle(
    input: StarstrataInput,
    click: Option<(f32, f32)>,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let mut panel = std::mem::take(&mut ui.inventory);
    let outcome = Screen::handle(
        &mut panel.screen,
        input,
        click,
        &mut Cx {
            engine,
            backend,
            handler,
            ui,
        },
    );
    if !matches!(outcome, Outcome::Stay) {
        panel.collapse();
    }
    ui.inventory = panel;
}

/// Follow the mouse: move the panel while its title bar is dragged, and
/// track what the pointer is over (the popup's row follows it). Reads the
/// cursor without taking `cursor_moved`, which the menus' hover reads next.
pub(super) fn follow_mouse(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    let panel = &mut ui.inventory;
    if !panel.expanded || !handler.cursor_moved {
        return;
    }
    let Some((cx, cy)) = handler.cursor else {
        return;
    };
    let fb = window_to_fb(handler, backend, cx as i32, cy as i32);
    let (x, y) = (fb.0 as i32, fb.1 as i32);
    if let Some((gx, gy)) = panel.drag {
        if !handler.left_down {
            panel.drag = None;
        } else if let Some(layout) = panel.layout(engine, backend) {
            panel.screen.origin =
                Some(clamp_origin((x - gx, y - gy), layout.panel.w, win(backend)));
            return;
        }
    }
    if ui.screens.any_open() {
        return;
    }
    Screen::point(&mut panel.screen, fb, engine, backend);
    if let MenuHit::Row(row) = Screen::hit(&panel.screen, fb, engine, backend) {
        if let Some(selected) = panel.screen.selected() {
            *selected = row;
        }
    }
}

#[cfg(test)]
mod tests;
