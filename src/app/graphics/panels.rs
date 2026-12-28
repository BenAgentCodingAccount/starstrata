//! The panels that open beside the game (inventory, skills, activity log):
//! on a small window two may want the same place, so the one just opened
//! closes those it would cover.

use starstrata::game::GameEngine;
use starstrata::render::ui::Rect;
use starstrata::render::RenderBackend;

use super::state::UiState;
use super::{activity_panel, skills_panel};

/// How many there are.
const PANELS: usize = 3;

/// Which are open: inventory, skills, log.
pub(super) fn open(ui: &UiState) -> [bool; PANELS] {
    [ui.inventory.expanded, ui.skills.open, ui.activity.open]
}

/// Where each open one is.
pub(super) fn rects(
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> [Option<Rect>; PANELS] {
    [
        ui.inventory.rect(engine, backend),
        ui.skills
            .open
            .then(|| skills_panel::rect(engine, backend, ui)),
        ui.activity
            .open
            .then(|| activity_panel::rect(engine, backend, ui)),
    ]
}

/// Close what covers a panel that is open now and was not `before`.
pub(super) fn make_room(
    before: [bool; PANELS],
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &mut UiState,
) {
    let now = open(ui);
    let Some(new) = (0..PANELS).find(|&i| now[i] && !before[i]) else {
        return;
    };
    let all = rects(engine, backend, ui);
    let covers = |i: usize| match (all[new], all[i]) {
        (Some(a), Some(b)) => i != new && before[i] && overlap(a, b),
        _ => false,
    };
    let close = [covers(0), covers(1), covers(2)];
    if close[0] {
        ui.inventory.collapse();
    }
    if close[1] {
        ui.skills.open = false;
    }
    if close[2] {
        ui.activity.toggle();
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

#[cfg(test)]
mod tests {
    use super::*;
    use starstrata::render::terminal::TerminalRenderer;

    fn after_opening(size: (u32, u32)) -> [bool; PANELS] {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(size.0, size.1).unwrap();
        let mut ui = UiState::default();
        ui.skills.open = true;
        let before = open(&ui);
        ui.inventory.expanded = true;
        make_room(before, &engine, &backend, &mut ui);
        open(&ui)
    }

    #[test]
    fn a_panel_opened_closes_only_what_it_covers() {
        assert_eq!(after_opening((1000, 720)), [true, false, false]);
        assert_eq!(after_opening((2176, 1224)), [true, true, false]);
    }
}
