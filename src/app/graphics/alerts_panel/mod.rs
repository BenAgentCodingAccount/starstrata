//! The alerts in the window: which cards show ([`starstrata::render::ui`]
//! lays them out), what dismissing one does, and the window that lists them
//! all ([`AlertsScreen`]). The engine finds and keeps them
//! ([`starstrata::game::alert_log`]); what is dismissed is only known here.
//!
//! - A click on a card points the free camera at the newest of its kind, and
//!   again at the next. Possessed, it opens the window.
//! - Its cross hides the kind until there is another of it, or until its time
//!   is up (`alerts.ron` `again`).
//! - A serious one that turns up slows the game to 1x.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use starstrata::game::alert_log::Case;
use starstrata::game::defs::AlertKind;
use starstrata::game::GameEngine;
use starstrata::launcher::options::Options;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::sheet::Sheet;
use starstrata::render::ui::{
    alert_cards, alerts_last, alerts_sheet, theme, AlertCard, AlertRow, AlertsPage, AlertsView,
    AlertsWindowHit, CardHit, CardsView, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::pointer::{show, Target};
use super::screens::{Cx, Outcome, Screen};
use super::state::UiState;
use super::time_control::SimSpeed;
use crate::app::winit_input::WinitInputHandler;

/// How long a new serious card stays lit.
const FLASH: Duration = Duration::from_secs(4);

/// What the window knows of the alerts between frames.
#[derive(Debug, Default)]
pub(super) struct AlertsPanel {
    /// Kinds dismissed: at which tick, and with how many cases ever.
    dismissed: BTreeMap<AlertKind, (u64, u64)>,
    /// How many cases there had been when last looked; `None` before the first
    /// look at a game.
    known: Option<u64>,
    /// Which serious kinds turned up when.
    flashes: BTreeMap<AlertKind, Instant>,
    /// The case each card's click showed last.
    shown: BTreeMap<AlertKind, u64>,
    /// The case N showed last.
    next: Option<u64>,
}

impl AlertsPanel {
    fn is_dismissed(&self, engine: &GameEngine, kind: AlertKind) -> bool {
        let Some(&(tick, count)) = self.dismissed.get(&kind) else {
            return false;
        };
        let again = u64::from(engine.defs().alert(kind).again) * 10;
        let open = &engine.alert_log().open;
        let of = |c: &&Case| c.kind == kind;
        engine.tick_count() < tick + again
            && open.iter().any(|c| of(&c))
            && !open.iter().filter(of).any(|c| c.number >= count)
    }

    fn dismiss(&mut self, engine: &GameEngine, kind: AlertKind) {
        let at = (engine.tick_count(), engine.alert_log().count);
        self.dismissed.insert(kind, at);
    }
}

/// See what is new: a serious one slows the game down.
pub(super) fn refresh(engine: &GameEngine, ui: &mut UiState) {
    let count = engine.alert_log().count;
    let Some(before) = ui.alerts.known.replace(count) else {
        return;
    };
    if before == count {
        return;
    }
    let new = engine
        .alert_log()
        .open
        .iter()
        .filter(|c| c.number >= before);
    let mut slow = false;
    for case in new.filter(|c| engine.defs().alert(c.kind).slows) {
        ui.alerts.flashes.insert(case.kind, Instant::now());
        slow = true;
    }
    let fast = matches!(ui.time.speed(), SimSpeed::Fast | SimSpeed::SuperFast);
    if slow && fast && ui.settings.slow_on_alert {
        ui.time.set(SimSpeed::Normal);
    }
}

/// The open cases of `kind`, the newest first.
fn cases(engine: &GameEngine, kind: AlertKind) -> Vec<&Case> {
    let open = engine.alert_log().open.iter().rev();
    open.filter(|c| c.kind == kind).collect()
}

/// The kinds that go on, the most serious first.
fn kinds(engine: &GameEngine) -> Vec<AlertKind> {
    let mut kinds: Vec<AlertKind> = engine.alert_log().open.iter().map(|c| c.kind).collect();
    kinds.sort_by_key(|&k| engine.defs().alert_rank(k));
    kinds.dedup();
    kinds
}

fn long(ticks: u64) -> String {
    match ticks / 10 {
        s if s < 60 => format!("{s} s"),
        s => format!("{} min", s / 60),
    }
}

fn cards(engine: &GameEngine, ui: &UiState) -> CardsView {
    let all = kinds(engine);
    let (hidden, shown): (Vec<AlertKind>, Vec<AlertKind>) = all
        .into_iter()
        .partition(|&k| ui.alerts.is_dismissed(engine, k));
    let now = engine.tick_count();
    let card = |kind: AlertKind| {
        let def = engine.defs().alert(kind);
        let lit = ui.alerts.flashes.get(&kind);
        AlertCard {
            kind,
            name: def.name.clone(),
            advice: def.advice.clone(),
            deadly: def.deadly,
            flash: lit.is_some_and(|at| {
                let for_ms = at.elapsed().as_millis();
                at.elapsed() < FLASH && for_ms / 350 % 2 == 0
            }),
            cases: cases(engine, kind)
                .iter()
                .map(|c| (c.what.clone(), long(now - c.began)))
                .collect(),
        }
    };
    CardsView {
        cards: shown.into_iter().map(card).collect(),
        dismissed: hidden.len(),
    }
}

/// The right edge of the cards: the window's, or beside what is open there;
/// `None` where that leaves no room.
fn right(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Option<i32> {
    let edge = backend.width() as i32 - theme::SCREEN_MARGIN;
    let open = super::panels::rects(engine, backend, ui);
    let beside = open.into_iter().flatten();
    let there = beside.filter(|r| r.right() > edge - 240 && r.y < 420);
    let right = there.map(|r| r.x - theme::GAP).min().unwrap_or(edge);
    (right > 260).then_some(right)
}

fn sheet(
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
    cursor: Option<(i32, i32)>,
) -> Sheet<CardHit> {
    let win = (backend.width(), backend.height());
    match right(engine, backend, ui) {
        Some(right) => alert_cards(&cards(engine, ui), right, win, cursor),
        None => Sheet::new(None),
    }
}

pub(super) fn elements(
    engine: &GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if engine.piloting().is_some() {
        return Vec::new();
    }
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| {
        let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
        (fx as i32, fy as i32)
    });
    sheet(engine, backend, ui, cursor).ui
}

fn under(
    (x, y): (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<CardHit> {
    if engine.piloting().is_some() {
        return None;
    }
    sheet(engine, backend, ui, None).at((x as i32, y as i32))
}

/// Whether framebuffer pixel `fb` is on a card or the button.
pub(super) fn covers(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    under(fb, engine, backend, ui).is_some()
}

/// A click at `fb`, which is on a card or the button. A right click dismisses
/// too.
pub(super) fn click(
    input: StarstrataInput,
    fb: (f32, f32),
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> bool {
    let Some(hit) = under(fb, engine, backend, ui) else {
        return false;
    };
    let left = matches!(input, StarstrataInput::MouseLeft { .. });
    match hit {
        CardHit::Dismiss(kind) => dismiss(kind, engine, ui),
        CardHit::Look(kind) if !left => dismiss(kind, engine, ui),
        CardHit::Look(kind) if engine.player().is_some() => {
            show(Target::Alert(kind), engine, backend, ui);
        }
        CardHit::Look(kind) => look_at_next(kind, engine, backend, ui),
        CardHit::Window if left => open_window(engine, ui),
        CardHit::Window => {}
    }
    true
}

/// Put the card of `kind` away, and the arrow to it.
fn dismiss(kind: AlertKind, engine: &GameEngine, ui: &mut UiState) {
    ui.alerts.dismiss(engine, kind);
    ui.pointer.forget(kind);
}

fn open_window(engine: &GameEngine, ui: &mut UiState) {
    let screen = AlertsScreen::open(engine, ui);
    ui.screens.push(screen);
}

/// Point the view at the newest of `kind`, or at the one after that shown last.
fn look_at_next(
    kind: AlertKind,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let all = cases(engine, kind);
    let last = ui.alerts.shown.get(&kind);
    let after = all.iter().position(|c| Some(&c.number) == last);
    let Some(case) = all.get(after.map_or(0, |i| (i + 1) % all.len())) else {
        return;
    };
    let number = case.number;
    ui.alerts.shown.insert(kind, number);
    show(Target::Case(number), engine, backend, ui);
}

/// N: point the view at the next of all that goes on and is not dismissed.
pub(super) fn next(engine: &mut GameEngine, backend: &mut RenderBackend, ui: &mut UiState) {
    let shown = kinds(engine).into_iter();
    let shown = shown.filter(|&k| !ui.alerts.is_dismissed(engine, k));
    let all: Vec<&Case> = shown.flat_map(|k| cases(engine, k)).collect();
    let after = all.iter().position(|c| Some(c.number) == ui.alerts.next);
    let Some(case) = all.get(after.map_or(0, |i| (i + 1) % all.len().max(1))) else {
        return ui.say("No alerts");
    };
    let words = format!("{}: {}", engine.defs().alert(case.kind).name, case.what);
    let number = case.number;
    ui.alerts.next = Some(number);
    if show(Target::Case(number), engine, backend, ui) {
        ui.say(words);
    }
}

/// The window that lists them all. The game goes on behind it.
#[derive(Default)]
pub(super) struct AlertsScreen {
    page: AlertsPage,
    first: usize,
    cursor: Option<(i32, i32)>,
    /// What was dismissed, and whether alerts slow the game, as of the last
    /// frame: a screen is drawn without the window's state.
    hidden: Vec<AlertKind>,
    slows: bool,
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl AlertsScreen {
    pub(super) fn open(engine: &GameEngine, ui: &UiState) -> Self {
        let mut screen = Self::default();
        screen.look(engine, ui);
        screen
    }

    fn look(&mut self, engine: &GameEngine, ui: &UiState) {
        let all = kinds(engine).into_iter();
        self.hidden = all.filter(|&k| ui.alerts.is_dismissed(engine, k)).collect();
        self.slows = ui.settings.slow_on_alert;
    }

    fn view(&self, engine: &GameEngine) -> AlertsView {
        let log = engine.alert_log();
        let now = engine.tick_count();
        let row = |c: &Case| {
            let def = engine.defs().alert(c.kind);
            let at = engine.time_at(c.began);
            let began = format!("Day {} {:02}:{:02}", at.day, at.hour, at.minute);
            let lasted = long(c.ended.unwrap_or(now).saturating_sub(c.began));
            AlertRow {
                number: c.number,
                name: def.name.clone(),
                deadly: def.deadly,
                what: c.what.clone(),
                when: format!("{began}, {lasted}"),
                dismissed: c.ended.is_none() && self.hidden.contains(&c.kind),
            }
        };
        let rows = match self.page {
            AlertsPage::Active => {
                let mut open: Vec<&Case> = log.open.iter().rev().collect();
                open.sort_by_key(|c| engine.defs().alert_rank(c.kind));
                open.into_iter().map(row).collect()
            }
            AlertsPage::History => log.past.iter().rev().map(row).collect(),
        };
        AlertsView {
            page: self.page,
            rows,
            active: log.open.len(),
            first: self.first,
            slows: self.slows,
        }
    }

    fn press(&mut self, hit: AlertsWindowHit, cx: &mut Cx) -> Outcome {
        match hit {
            AlertsWindowHit::Close => return Outcome::Close,
            AlertsWindowHit::Panel => {}
            AlertsWindowHit::Page(page) => (self.page, self.first) = (page, 0),
            AlertsWindowHit::Look(number) => {
                let log = cx.engine.alert_log();
                let past = log.past.iter().find(|c| c.number == number);
                let target = past.map_or(Target::Case(number), |c| Target::Place(c.at));
                show(target, cx.engine, cx.backend, cx.ui);
                return Outcome::Close;
            }
            AlertsWindowHit::Dismiss(number) => {
                let open = &cx.engine.alert_log().open;
                if let Some(kind) = open.iter().find(|c| c.number == number).map(|c| c.kind) {
                    match self.hidden.contains(&kind) {
                        true => drop(cx.ui.alerts.dismissed.remove(&kind)),
                        false => dismiss(kind, cx.engine, cx.ui),
                    }
                }
            }
            AlertsWindowHit::DismissAll => {
                for kind in kinds(cx.engine) {
                    dismiss(kind, cx.engine, cx.ui);
                }
            }
            AlertsWindowHit::Slows => {
                let on = !cx.ui.settings.slow_on_alert;
                cx.ui.settings.slow_on_alert = on;
                if let Err(e) = Options::save_slow_on_alert(&cx.ui.options_path, on) {
                    cx.ui.say(format!("Could not save settings: {e}"));
                }
            }
        }
        self.look(cx.engine, cx.ui);
        Outcome::Stay
    }
}

impl Screen for AlertsScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        alerts_sheet(&self.view(engine), win(backend), self.cursor).ui
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let sheet = alerts_sheet(&self.view(engine), win(backend), None);
        match sheet.at((at.0 as i32, at.1 as i32)) {
            None => MenuHit::Outside,
            Some(AlertsWindowHit::Close) => MenuHit::Close,
            Some(_) => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        use StarstrataInput as I;
        let view = self.view(cx.engine);
        let win = win(cx.backend);
        if let Some(at) = click {
            let sheet = alerts_sheet(&view, win, None);
            return match sheet.at((at.0 as i32, at.1 as i32)) {
                Some(hit) => self.press(hit, cx),
                None => Outcome::Close,
            };
        }
        let last = alerts_last(view.rows.len(), win.1);
        match input {
            I::Back | I::Interact => return Outcome::Close,
            I::Down | I::FaceDown => self.first = (self.first + 1).min(last),
            I::Up | I::FaceUp => self.first = self.first.min(last).saturating_sub(1),
            I::Left | I::Right => {
                let page = match self.page {
                    AlertsPage::Active => AlertsPage::History,
                    AlertsPage::History => AlertsPage::Active,
                };
                return self.press(AlertsWindowHit::Page(page), cx);
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
