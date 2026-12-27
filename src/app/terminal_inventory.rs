//! The inventory screen in the terminal: keys only, drawn as text over the
//! map (the terminal renderer prints text blocks from `snapshot.ui`).

use starstrata::game::GameEngine;
use starstrata::render::snapshot::RenderSnapshot;
use starstrata::render::ui::widgets::{plain_lines, Rich};
use starstrata::render::ui::{
    Anchor, EngineRules, InvCx, InvEffect, InvInput, InventoryScreen, InventoryView, UiElement,
};
use starstrata::render::StarstrataInput;

/// The open inventory screen, if any, and a health analyzer readout shown
/// under it until the next key.
#[derive(Default)]
pub(crate) struct TerminalInventory(Option<InventoryScreen>, Vec<Rich>);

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
        self.1.clear();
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
            InvEffect::ScanSelf => self.1 = scan_lines(engine),
            InvEffect::Describe(item) => self.1 = about_lines(engine, item),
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
        let mut lines = plain_lines(screen.text_lines(&view));
        lines.extend(self.1.iter().cloned());
        snapshot.ui.push(UiElement::TextBlock {
            anchor: Anchor::TopLeft,
            x: 0,
            y: 0,
            lines,
            size: 0,
        });
    }
}

/// What `item` is, under its name.
fn about_lines(engine: &GameEngine, item: u64) -> Vec<Rich> {
    let kind = engine.item_view(item).map(|v| v.row.kind);
    let Some(text) = kind.and_then(|k| engine.defs().item_text(k)) else {
        return Vec::new();
    };
    let name = engine.defs().item_name(text.item);
    let heading = format!("{name} ({}):", text.class);
    vec![Rich::default(), heading.into(), (&text.about).into()]
}

/// The player's health analyzer readout, under a heading.
fn scan_lines(engine: &GameEngine) -> Vec<Rich> {
    let Some(scan) = engine.player().and_then(|p| engine.scan_of(p)) else {
        return Vec::new();
    };
    let mut lines = vec![Rich::default(), "Health analyzer:".into()];
    lines.extend(starstrata::render::medical_text::scan_lines(
        engine.defs(),
        &scan,
    ));
    lines
}
