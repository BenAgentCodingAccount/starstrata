//! The skills panel ([`starstrata::render::ui::skills_elements`]), the
//! same with someone possessed and in the free camera, open beside the
//! game as the inventory panel is. K, its tab (beside the inventory's,
//! with someone possessed) or the free camera bar's Skills button open
//! and close it.
//!
//! It shows the possessed person; with nobody possessed, the selected:
//! one sheet, and with several a row of their names along its top to pick
//! whose (the pick is kept while they stay selected, else the first).
//! Clicks on it are its own.

use starstrata::game::clock::Slot;
use starstrata::game::GameEngine;
use starstrata::render::ui::widgets::close_button;
use starstrata::render::ui::{
    chooser_at, page_at, panel_rect, schedule_at, skills_elements, skills_tab_elements,
    skills_tab_rect, Page, Rect, ScheduleSpot, ScheduleView, SkillsPanelView, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// The panel's state between frames.
#[derive(Debug)]
pub(super) struct SkillsPanel {
    pub open: bool,
    /// Whose sheet was picked from the row of names.
    pick: Option<u64>,
    page: Page,
    /// What a click on an hour of the Schedule page makes it.
    brush: Slot,
    /// The left button went down on an hour and is still held.
    painting: bool,
}

impl Default for SkillsPanel {
    fn default() -> Self {
        Self {
            open: false,
            pick: None,
            page: Page::default(),
            brush: Slot::Sleep,
            painting: false,
        }
    }
}

impl SkillsPanel {
    /// Open it, or close it when open.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Open it at everyone's hours, or close it when open there.
    pub fn toggle_schedule(&mut self) {
        self.open = !(self.open && self.page == Page::Schedule);
        self.page = Page::Schedule;
    }

    /// Open it at the mood of whoever is selected.
    pub fn show_mood(&mut self) {
        self.open = true;
        self.page = Page::Mood;
    }
}

/// What the panel shows now.
pub(super) fn view(engine: &GameEngine, ui: &UiState) -> SkillsPanelView {
    let ids = match engine.player_id() {
        Some(id) => vec![id],
        None => ui.selection.ids().to_vec(),
    };
    let people: Vec<(u64, String)> = ids
        .into_iter()
        .filter_map(|id| Some((id, engine.skill_sheet(id)?.name.to_string())))
        .collect();
    let picked = ui.skills.pick.filter(|p| people.iter().any(|q| q.0 == *p));
    let shown = picked.or(people.first().map(|p| p.0));
    SkillsPanelView {
        sheet: shown.and_then(|id| engine.skill_sheet(id)),
        page: ui.skills.page,
        mood: shown.and_then(|id| {
            let mood = engine.mood_sheet(id)?;
            let band = engine.mood_band(mood.points);
            Some((mood, band))
        }),
        schedule: (ui.skills.page == Page::Schedule).then(|| schedule(engine, ui)),
        people,
    }
}

/// Everyone's hours.
fn schedule(engine: &GameEngine, ui: &UiState) -> ScheduleView {
    let shifts = engine.defs().day.shifts.iter();
    ScheduleView {
        rows: engine.schedules(),
        shifts: shifts.map(|s| s.name.clone()).collect(),
        brush: ui.skills.brush,
        hour: engine.ship_time().hour,
    }
}

/// While the left button is held after a click on an hour, every hour the
/// cursor comes over is painted too. Once a frame.
pub(super) fn paint(
    engine: &mut GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    ui.skills.painting &= handler.left_down && ui.skills.open;
    let (true, Some((x, y))) = (ui.skills.painting, handler.cursor) else {
        return;
    };
    let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
    let at = (fx as i32, fy as i32);
    let spot = schedule_at(&view(engine, ui), win(backend), at);
    if let Some(ScheduleSpot::Hour(id, hour)) = spot {
        engine.set_hour(id, hour, ui.skills.brush);
    }
}

/// Whether the tab shows: with someone possessed, but not at a helm, whose
/// display is there.
fn has_tab(engine: &GameEngine) -> bool {
    engine.player().is_some() && engine.piloting().is_none()
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// The tab (with someone possessed), then the open panel.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    let w = win(backend);
    let cursor = handler
        .cursor
        .filter(|_| !ui.screens.any_open())
        .map(|(x, y)| {
            let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
            (fx as i32, fy as i32)
        });
    let mut out = Vec::new();
    if has_tab(engine) {
        let on = cursor.is_some_and(|(x, y)| skills_tab_rect(w).contains(x, y));
        out.extend(skills_tab_elements(w, ui.skills.open, on));
    }
    if ui.skills.open {
        out.extend(skills_elements(&view(engine, ui), w, cursor));
    }
    out
}

/// The box it has when open.
pub(super) fn rect(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Rect {
    panel_rect(&view(engine, ui), win(backend))
}

/// Whether framebuffer pixel `fb` is on the tab or the open panel.
pub(super) fn covers(
    (fx, fy): (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    let (x, y) = (fx as i32, fy as i32);
    let w = win(backend);
    let on_tab = has_tab(engine) && skills_tab_rect(w).contains(x, y);
    on_tab || (ui.skills.open && panel_rect(&view(engine, ui), w).contains(x, y))
}

/// Take `input` if it is a click on the tab or the open panel: the tab
/// opens or closes it, its close button closes it, a name in the row picks
/// whose sheet shows.
/// Returns whether it was taken.
pub(super) fn click(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (I::MouseLeft { x, y } | I::MouseRight { x, y }) = input else {
        return false;
    };
    let fb = window_to_fb(handler, backend, x, y);
    if !covers(fb, engine, backend, ui) {
        return false;
    }
    if !matches!(input, I::MouseLeft { .. }) {
        return true;
    }
    let (px, py) = (fb.0 as i32, fb.1 as i32);
    let w = win(backend);
    if has_tab(engine) && skills_tab_rect(w).contains(px, py) {
        ui.skills.toggle();
    } else if close_button(rect(engine, backend, ui)).contains(px, py) {
        ui.skills.open = false;
    } else if let Some(id) = chooser_at(&view(engine, ui), w, (px, py)) {
        ui.skills.pick = Some(id);
    } else if let Some(page) = page_at(&view(engine, ui), w, (px, py)) {
        ui.skills.page = page;
    } else if let Some(spot) = schedule_at(&view(engine, ui), w, (px, py)) {
        match spot {
            ScheduleSpot::Brush(slot) => ui.skills.brush = slot,
            ScheduleSpot::Shift(id, shift) => {
                engine.set_shift(id, shift);
            }
            ScheduleSpot::Hour(id, hour) => {
                engine.set_hour(id, hour, ui.skills.brush);
                ui.skills.painting = true;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests;
