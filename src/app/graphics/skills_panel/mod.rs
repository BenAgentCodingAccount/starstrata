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
use starstrata::game::medical::{MedicalOrder, Organ};
use starstrata::game::view::BodySheet;
use starstrata::game::GameEngine;
use starstrata::render::ui::widgets::close_button;
use starstrata::render::ui::{
    chooser_at, health_at, kills, page_at, panel_rect, schedule_at, skills_elements,
    skills_tab_elements, skills_tab_rect, HealthSpot, HealthView, Page, PartSort, PartsView, Rect,
    ScheduleSpot, ScheduleView, SkillsPanelView, UiElement,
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
    /// Whose Health page was asked for by name: a patient who need not be
    /// selected, one of the dead or an enemy who is down.
    patient: Option<u64>,
    /// The socket a part is being chosen for.
    pick_for: Option<Organ>,
    sort: PartSort,
    turned: bool,
    first: usize,
    /// Asked once whether to take this out of someone who can't live
    /// without.
    sure: Option<Organ>,
}

impl Default for SkillsPanel {
    fn default() -> Self {
        Self {
            open: false,
            pick: None,
            page: Page::default(),
            brush: Slot::Sleep,
            painting: false,
            patient: None,
            pick_for: None,
            sort: PartSort::default(),
            turned: false,
            first: 0,
            sure: None,
        }
    }
}

impl SkillsPanel {
    /// Open it, or close it when open.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.patient = None;
    }

    /// Open it at everyone's hours, or close it when open there.
    pub fn toggle_schedule(&mut self) {
        self.open = !(self.open && self.page == Page::Schedule);
        self.page = Page::Schedule;
    }

    /// Open it at the Health page of the person `id`.
    pub fn show_health(&mut self, id: u64) {
        self.open = true;
        self.page = Page::Health;
        self.patient = Some(id);
        self.pick_for = None;
        self.sure = None;
    }

    /// Open it at the mood of whoever is selected.
    pub fn show_mood(&mut self) {
        self.open = true;
        self.page = Page::Mood;
    }
}

/// What the panel shows now.
pub(super) fn view(engine: &GameEngine, ui: &UiState) -> SkillsPanelView {
    let patient = ui
        .skills
        .patient
        .filter(|&id| engine.body_sheet(id).is_some());
    let ids = match (patient, engine.player_id()) {
        (Some(id), _) | (None, Some(id)) => vec![id],
        (None, None) => ui.selection.ids().to_vec(),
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
        health: shown
            .filter(|_| ui.skills.page == Page::Health)
            .and_then(|id| health(engine, ui, id)),
        schedule: (ui.skills.page == Page::Schedule).then(|| schedule(engine, ui)),
        people,
    }
}

/// The Health page of the person `id`.
fn health(engine: &GameEngine, ui: &UiState, id: u64) -> Option<HealthView> {
    let its = &ui.skills;
    let parts = its.pick_for.map(|organ| {
        let rows = engine.part_choices(id, organ);
        PartsView {
            organ,
            first: its.first.min(rows.len().saturating_sub(1)),
            rows,
            sort: its.sort,
            turned: its.turned,
        }
    });
    Some(HealthView {
        body: engine.body_sheet(id)?,
        parts,
        sure: its.sure,
    })
}

/// A click on `spot` of the Health page of `body`.
fn click_health(engine: &mut GameEngine, ui: &mut UiState, body: &BodySheet, spot: HealthSpot) {
    let its = &mut ui.skills;
    let sure = its.sure.take();
    match spot {
        HealthSpot::Tend => {
            engine.order_care(body.id, MedicalOrder::Tend);
        }
        HealthSpot::Extract(organ) => {
            let order = MedicalOrder::Extract(organ);
            if let Some(there) = body.orders.iter().position(|o| o.order == order) {
                engine.cancel_care(body.id, there);
            } else if kills(body, organ) && sure != Some(organ) {
                its.sure = Some(organ);
            } else {
                engine.order_care(body.id, order);
            }
        }
        HealthSpot::Pick(organ) => {
            its.pick_for = Some(organ);
            its.first = 0;
        }
        HealthSpot::Back => its.pick_for = None,
        HealthSpot::Take(item) => {
            if let Some(organ) = its.pick_for.take() {
                engine.order_care(body.id, MedicalOrder::Install { organ, item });
            }
        }
        HealthSpot::Sort(by) => {
            its.turned = its.sort == by && !its.turned;
            its.sort = by;
        }
        HealthSpot::Cancel(place) => {
            engine.cancel_care(body.id, place);
        }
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

/// The wheel over the open panel scrolls the parts to choose from.
pub(super) fn wheel(
    engine: &GameEngine,
    backend: &RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let (notches, Some((x, y))) = (handler.wheel, handler.cursor) else {
        return;
    };
    let fb = window_to_fb(handler, backend, x as i32, y as i32);
    if notches != 0 && ui.skills.open && covers(fb, engine, backend, ui) {
        let most = view(engine, ui).health.and_then(|h| h.parts);
        let most = most.map_or(0, |p| p.rows.len().saturating_sub(1));
        let first = ui.skills.first.saturating_add_signed(-(notches as isize));
        ui.skills.first = first.min(most);
        handler.wheel = 0;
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
        ui.skills.patient = None;
    } else if let Some(id) = chooser_at(&view(engine, ui), w, (px, py)) {
        ui.skills.pick = Some(id);
        (ui.skills.pick_for, ui.skills.sure) = (None, None);
    } else if let Some(page) = page_at(&view(engine, ui), w, (px, py)) {
        ui.skills.page = page;
        (ui.skills.pick_for, ui.skills.sure) = (None, None);
    } else if let Some(spot) = health_at(&view(engine, ui), w, (px, py)) {
        if let Some(health) = view(engine, ui).health {
            click_health(engine, ui, &health.body, spot);
        }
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
