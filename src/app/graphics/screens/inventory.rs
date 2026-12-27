//! The inventory screen in the window: the engine's view in, clicks and
//! hover by framebuffer pixel, the item menu and quantity prompt hit-tested
//! as menus (they are the screen's last element). It is never pushed on
//! the stack: the inventory panel (`inventory_panel/`) uses this impl.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    EngineRules, InvCx, InvEffect, InvInput, InventoryScreen, InventoryView, Popup, PopupHit,
    UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

/// The window's size in framebuffer pixels.
fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for InventoryScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let Some(view) = InventoryView::of_player(engine, &self.open) else {
            return Vec::new();
        };
        InventoryScreen::elements(self, &view, win(backend))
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
            (Some(at), Some(_)) => InvInput::Popup(match self.hit(at, cx.engine, cx.backend) {
                MenuHit::Outside | MenuHit::Close => PopupHit::Outside,
                MenuHit::Panel => PopupHit::Panel,
                MenuHit::Page(row) => {
                    if let Some(selected) = self.selected() {
                        *selected = row;
                    }
                    PopupHit::Panel
                }
                MenuHit::Row(row) => PopupHit::Row(row),
            }),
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
                target: cx.ui.target,
            },
        );
        match effect {
            InvEffect::None => Outcome::Stay,
            InvEffect::Close => Outcome::Close,
            InvEffect::Enqueue(command) => {
                cx.engine.enqueue(command);
                Outcome::Stay
            }
            InvEffect::Describe(item) => {
                let screen = super::ItemScreen::open(cx.engine, item, None);
                cx.ui.screens.open(screen);
                Outcome::Stay
            }
            InvEffect::ScanSelf => {
                let engine = &*cx.engine;
                if let Some(scan) = engine.player().and_then(|p| engine.scan_of(p)) {
                    let title = "Health analyzer: you".to_string();
                    let screen =
                        starstrata::render::mouse::LookScreen::scan(engine.defs(), &scan, title);
                    cx.ui.screens.push(screen);
                }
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
                // Hovering doesn't treat: no target needed.
                target: Default::default(),
            };
            InventoryScreen::point(self, (fx as i32, fy as i32), &cx);
        }
    }
}
