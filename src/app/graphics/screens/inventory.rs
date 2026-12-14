//! The inventory screen in the window: the engine's view in, clicks and
//! hover by framebuffer pixel, the item menu and quantity prompt hit-tested
//! as menus (they are the screen's last element).

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    EngineRules, InvCx, InvEffect, InvInput, InventoryScreen, InventoryView, Popup, PopupHit,
    UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::super::glue::fit_on_screen;
use super::{hit, Cx, Outcome, Screen};

/// The window's size in framebuffer pixels.
fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// The screen opened by a number key: the cursor on that row of the
/// first pane.
pub(in crate::app::graphics) fn open_at_row(engine: &GameEngine, row: u8) -> InventoryScreen {
    let mut screen = InventoryScreen::new();
    if let Some(view) = InventoryView::of_player(engine, &screen.open) {
        let cx = InvCx {
            view: &view,
            rules: &EngineRules(engine),
            win: (0, 0),
        };
        screen.handle(InvInput::Key(StarstrataInput::SlotKey(row)), &cx);
    }
    screen
}

impl Screen for InventoryScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let Some(view) = InventoryView::of_player(engine, &self.open) else {
            return Vec::new();
        };
        let mut elements = InventoryScreen::elements(self, &view, win(backend));
        if matches!(self.popup, Some(Popup::Menu(_))) {
            if let Some(menu) = elements.pop() {
                elements.push(fit_on_screen(backend, menu));
            }
        }
        elements
    }

    /// The open popup's row (hover and the wheel move it).
    fn selected(&mut self) -> Option<&mut usize> {
        match &mut self.popup {
            Some(Popup::Menu(menu)) => Some(&mut menu.menu.selected),
            Some(Popup::Prompt { prompt, .. }) => Some(&mut prompt.selected),
            None => None,
        }
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let input = match (click, &self.popup) {
            (Some((fx, fy)), Some(_)) => {
                InvInput::Popup(match hit(self, fx, fy, cx.engine, cx.backend) {
                    MenuHit::Outside | MenuHit::Close => PopupHit::Outside,
                    MenuHit::Panel => PopupHit::Panel,
                    MenuHit::Row(row) => PopupHit::Row(row),
                })
            }
            (Some((fx, fy)), None) => InvInput::Click {
                at: (fx as i32, fy as i32),
                right: matches!(input, StarstrataInput::MouseRight { .. }),
            },
            (None, _) => InvInput::Key(input),
        };
        let Some(view) = InventoryView::of_player(cx.engine, &self.open) else {
            return Outcome::Close;
        };
        let effect = InventoryScreen::handle(
            self,
            input,
            &InvCx {
                view: &view,
                rules: &EngineRules(cx.engine),
                win: win(cx.backend),
            },
        );
        match effect {
            InvEffect::None => Outcome::Stay,
            InvEffect::Close => Outcome::Close,
            InvEffect::Enqueue(command) => {
                cx.engine.enqueue(command);
                Outcome::Stay
            }
        }
    }

    fn point(&mut self, (fx, fy): (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) {
        if let Some(view) = InventoryView::of_player(engine, &self.open) {
            let cx = InvCx {
                view: &view,
                rules: &EngineRules(engine),
                win: win(backend),
            };
            InventoryScreen::point(self, (fx as i32, fy as i32), &cx);
        }
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }
}
