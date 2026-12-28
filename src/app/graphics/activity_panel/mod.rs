//! The activity log's panel in the window ([`starstrata::render::ui`] lays
//! it out and draws it): which entries show, and what its keys and clicks
//! do. It sits in the bottom-right corner and the game goes on around it.
//!
//! - L, or a click on the bar, opens it; its button closes it.
//! - A tab shows one topic; the search box keeps the entries with every
//!   word typed. While it is typed into, keys go to it (Esc or Enter ends
//!   that).
//! - The wheel scrolls it; it stays put while scrolled back and else
//!   follows the newest.
//! - A click on an entry points the free camera at where it happened.

use starstrata::game::activity::Topic;
use starstrata::game::GameEngine;
use starstrata::render::health_hud;
use starstrata::render::ui::{
    activity_elements, activity_hit, activity_rect, first_end, theme, ActivityView, LogHit,
    LogLine, Rect, Room, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{look_at, window_to_fb};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// How high the open panel may reach: under the clock's buttons.
const TOP: i32 = 104;
/// How far right of the possessed person it keeps.
const BESIDE: i32 = 40;
/// Entries a notch of the wheel scrolls.
const NOTCH: usize = 3;
/// The longest search.
const SEARCH_LEN: usize = 60;

/// The panel's state between frames.
#[derive(Debug, Default)]
pub(super) struct ActivityPanel {
    pub open: bool,
    tab: Option<Topic>,
    search: String,
    typing: bool,
    /// The number of the last entry shown, while scrolled back.
    held_at: Option<u64>,
    /// What `newest` was made from: how many were written, and the first
    /// one's tick.
    noted: Option<(u64, u64)>,
    /// What `lines` was made from: that, the tab and the search.
    made_from: Option<((u64, u64), Option<Topic>, String)>,
    /// The entries that match, oldest first; kept up only while it is open.
    lines: Vec<LogLine>,
    newest: Option<LogLine>,
}

impl ActivityPanel {
    /// Whether keys go to its search box.
    pub fn wants_text(&self) -> bool {
        self.open && self.typing
    }

    pub(super) fn toggle(&mut self) {
        self.open = !self.open;
        self.typing = false;
        self.held_at = None;
    }

    /// One past the last entry shown.
    fn end(&self) -> usize {
        let Some(last) = self.held_at else {
            return self.lines.len();
        };
        self.lines.partition_point(|l| l.number <= last)
    }

    fn view(&self) -> ActivityView<'_> {
        ActivityView {
            open: self.open,
            tab: self.tab,
            search: &self.search,
            typing: self.typing,
            lines: &self.lines,
            end: self.end(),
            newest: self.newest.as_ref(),
        }
    }

    /// Scroll by `by` entries, back in time when negative.
    fn scroll(&mut self, by: isize, room: Room) {
        let all = self.lines.len();
        let least = first_end(&self.view(), room);
        let end = self
            .end()
            .saturating_add_signed(by)
            .clamp(least.min(all), all);
        self.held_at = match end {
            0 => None,
            end if end == all => None,
            end => Some(self.lines[end - 1].number),
        };
    }
}

/// Pick the entries that show again if there are new ones or the tab or
/// the search changed: closed, only the newest shows.
pub(super) fn refresh(engine: &GameEngine, ui: &mut UiState) {
    let log = engine.activity();
    let panel = &mut ui.activity;
    // The first entry's tick tells one game from another.
    let first = log.entries.front().map_or(0, |e| e.tick);
    let oldest = log.written - log.entries.len() as u64;
    let line = |(i, e): (usize, &starstrata::game::activity::Entry)| LogLine {
        number: oldest + i as u64,
        tick: e.tick,
        topic: e.topic,
        tone: e.tone,
        text: e.text.clone(),
    };
    let written = (log.written, first);
    if panel.noted.replace(written) != Some(written) {
        panel.newest = log.entries.back().map(|e| line((log.entries.len() - 1, e)));
    }
    let from = (written, panel.tab, panel.search.clone());
    if !panel.open || panel.made_from.as_ref() == Some(&from) {
        return;
    }
    let search = panel.search.to_lowercase();
    let words: Vec<&str> = search.split_whitespace().collect();
    let wanted = |e: &starstrata::game::activity::Entry| {
        let text = || e.text.to_lowercase();
        panel.tab.is_none_or(|t| t == e.topic)
            && (words.is_empty() || {
                let text = text();
                words.iter().all(|w| text.contains(w))
            })
    };
    let entries = log.entries.iter().enumerate();
    panel.lines = entries.filter(|(_, e)| wanted(e)).map(line).collect();
    panel.made_from = Some(from);
}

/// Where the panel goes: the bottom-right corner. With someone possessed,
/// over their health and clear of them in the middle of the window; else
/// above the free camera's bar where that reaches under it.
fn room(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Room {
    let (w, h) = (backend.width() as i32, backend.height() as i32);
    let margin = theme::SCREEN_MARGIN;
    let corner = Room {
        left: margin,
        right: w - margin,
        bottom: h - margin,
        top: TOP,
    };
    if engine.player().is_some() {
        return Room {
            left: w / 2 + BESIDE,
            bottom: health_hud::top_edge((w as u32, h as u32)),
            ..corner
        };
    }
    let bar = super::rts_bar::bounds(engine, backend, ui);
    let left = activity_rect(true, corner).x;
    let clear = bar.iter().all(|r| r.right() + margin <= left);
    let bar_top = bar.iter().map(|r| r.y).min().unwrap_or(h);
    match clear {
        true => corner,
        false => Room {
            bottom: bar_top - theme::GAP,
            ..corner
        },
    }
}

fn pixel(handler: &WinitInputHandler, backend: &RenderBackend, (x, y): (i32, i32)) -> (i32, i32) {
    let (fx, fy) = window_to_fb(handler, backend, x, y);
    (fx as i32, fy as i32)
}

/// Where the mouse is, unless a screen has it.
fn cursor(
    handler: &WinitInputHandler,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<(i32, i32)> {
    let (x, y) = handler.cursor.filter(|_| !ui.screens.any_open())?;
    Some(pixel(handler, backend, (x as i32, y as i32)))
}

/// The panel, or its bar while it is closed.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    let cursor = cursor(handler, backend, ui);
    let words = super::frame::words(engine, ui);
    let room = room(engine, backend, ui);
    activity_elements(&ui.activity.view(), words, room, cursor)
}

/// Its box, open or closed.
pub(super) fn rect(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Rect {
    activity_rect(ui.activity.open, room(engine, backend, ui))
}

/// Whether framebuffer pixel `fb` is on the panel.
pub(super) fn covers(
    (x, y): (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    rect(engine, backend, ui).contains(x as i32, y as i32)
}

/// Scroll by the wheel's `notches` since the last look (up is back in
/// time), if the mouse is on the open panel; else they are left.
pub(super) fn wheel(
    engine: &GameEngine,
    backend: &RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let notches = handler.wheel;
    let on = cursor(handler, backend, ui)
        .is_some_and(|(x, y)| covers((x as f32, y as f32), engine, backend, ui));
    if notches != 0 && on && ui.activity.open {
        let room = room(engine, backend, ui);
        let by = -(notches as isize) * NOTCH as isize;
        ui.activity.scroll(by, room);
        handler.wheel = 0;
    }
}

/// Take `input` if it is the panel's key or typing in its search box, which
/// a click anywhere ends. Returns whether it was taken.
pub(super) fn key(input: StarstrataInput, ui: &mut UiState) -> bool {
    use StarstrataInput as I;
    match input {
        I::ToggleActivityLog => {
            ui.activity.toggle();
            true
        }
        I::MouseLeft { .. } | I::MouseRight { .. } => {
            ui.activity.typing = false;
            false
        }
        _ => ui.activity.wants_text() && type_in(input, &mut ui.activity),
    }
}

/// Take `input` if it is a click on the panel (a right click there does
/// nothing). Returns whether it was taken.
pub(super) fn click(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (I::MouseLeft { x, y } | I::MouseRight { x, y }) = input else {
        return false;
    };
    let at = pixel(handler, backend, (x, y));
    let room = room(engine, backend, ui);
    let Some(hit) = activity_hit(&ui.activity.view(), room, at) else {
        return false;
    };
    if matches!(input, I::MouseLeft { .. }) {
        press(hit, engine, backend, ui);
    }
    true
}

/// A key while the search box is typed into. Returns whether it was one
/// for it.
fn type_in(input: StarstrataInput, panel: &mut ActivityPanel) -> bool {
    use StarstrataInput as I;
    match input {
        I::TextChar(c) => {
            if panel.search.chars().count() < SEARCH_LEN {
                panel.search.push(c);
            }
        }
        I::TextBackspace => {
            panel.search.pop();
        }
        I::Back | I::Confirm => panel.typing = false,
        _ => return false,
    }
    panel.held_at = None;
    true
}

/// A left click on `hit`.
fn press(hit: LogHit, engine: &mut GameEngine, backend: &mut RenderBackend, ui: &mut UiState) {
    let panel = &mut ui.activity;
    match hit {
        LogHit::Toggle => panel.toggle(),
        LogHit::Tab(tab) => {
            panel.tab = tab;
            panel.held_at = None;
        }
        LogHit::Search => panel.typing = true,
        LogHit::Clear => {
            panel.search.clear();
            panel.typing = true;
            panel.held_at = None;
        }
        LogHit::Newest => panel.held_at = None,
        LogHit::Entry(number) => go_to(number, engine, backend, ui),
        LogHit::Panel => {}
    }
}

/// Point the free camera at where entry `number` happened.
fn go_to(number: u64, engine: &mut GameEngine, backend: &mut RenderBackend, ui: &mut UiState) {
    let log = engine.activity();
    let oldest = log.written - log.entries.len() as u64;
    let entry = number.checked_sub(oldest);
    let at = entry.and_then(|i| log.entries.get(i as usize)?.at);
    let Some(at) = at else { return };
    if engine.player().is_some() {
        ui.say("Free the camera (Tab) to look there");
    } else if !look_at(at, engine, backend) {
        ui.say("That place is gone");
    }
}

#[cfg(test)]
mod tests;
