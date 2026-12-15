//! The inventory screen in the terminal: keys only, drawn as text over the
//! map (the terminal renderer prints text blocks from `snapshot.ui`).

use starstrata::game::GameEngine;
use starstrata::render::snapshot::RenderSnapshot;
use starstrata::render::ui::{
    Anchor, EngineRules, InvCx, InvEffect, InvInput, InventoryScreen, InventoryView, UiElement,
};
use starstrata::render::StarstrataInput;

/// The open inventory screen, if any.
#[derive(Default)]
pub(crate) struct TerminalInventory(Option<InventoryScreen>);

impl TerminalInventory {
    /// Whether it is open (keys then go to it).
    pub(crate) fn is_open(&self) -> bool {
        self.0.is_some()
    }

    /// Open it.
    pub(crate) fn open(&mut self) {
        self.0 = Some(InventoryScreen::new());
    }

    /// Send `input` to the open screen, queueing what it decides.
    pub(crate) fn handle(&mut self, input: StarstrataInput, engine: &mut GameEngine) {
        let Some(screen) = &mut self.0 else {
            return;
        };
        let Some(view) = InventoryView::of_player(engine, &screen.open) else {
            self.0 = None;
            return;
        };
        let cx = InvCx {
            view: &view,
            rules: &EngineRules(engine),
            win: (0, 0),
            // The terminal has no doll to aim with: treatment goes to the
            // chest, or the worst part it helps.
            target: Default::default(),
        };
        match screen.handle(InvInput::Key(input), &cx) {
            InvEffect::None => {}
            InvEffect::Close => self.0 = None,
            InvEffect::Enqueue(command) => engine.enqueue(command),
        }
    }

    /// Add the screen's text to `snapshot`, while it is open.
    pub(crate) fn draw_into(&self, engine: &GameEngine, snapshot: &mut RenderSnapshot) {
        let Some(screen) = &self.0 else {
            return;
        };
        let Some(view) = InventoryView::of_player(engine, &screen.open) else {
            return;
        };
        snapshot.ui.push(UiElement::TextBlock {
            anchor: Anchor::TopLeft,
            x: 0,
            y: 0,
            lines: screen.text_lines(&view),
            size: 0,
        });
    }
}
