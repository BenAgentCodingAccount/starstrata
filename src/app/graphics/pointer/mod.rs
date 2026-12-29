//! Showing where something is: what was clicked in the alerts, the activity
//! log or the resource readout ([`show`]). With nobody possessed the view
//! goes there and white corners mark the tile until the view moves on.
//! Possessed, an arrow leads there instead ([`starstrata::render::pointer`]),
//! until they are there, it is over, or the same is clicked again.

use starstrata::game::defs::AlertKind;
use starstrata::game::view::{Leads, WayView};
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::snapshot::RenderSnapshot;
use starstrata::render::RenderBackend;

use super::glue::{camera, look_at};
use super::state::UiState;

/// This many steps from it, someone has arrived.
const ARRIVED: usize = 3;
/// This many tiles off, whoever had arrived has gone on.
const LEFT: u16 = 6;
/// How often the way is looked for while they stand still, in ticks.
const EVERY: u64 = 10;

/// What is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    /// Everywhere an alert of this kind goes on.
    Alert(AlertKind),
    /// The one alert of this number.
    Case(u64),
    /// The item with this `PersistId`.
    Item(u64),
    Place(Position),
}

impl Target {
    /// Where it is now; nowhere once it is over.
    fn places(self, engine: &GameEngine) -> Vec<Position> {
        let open = engine.alert_log().open.iter();
        match self {
            Self::Alert(kind) => open.filter(|c| c.kind == kind).map(|c| c.at).collect(),
            Self::Case(number) => open.filter(|c| c.number == number).map(|c| c.at).collect(),
            Self::Item(id) => engine.item_at(id).into_iter().collect(),
            Self::Place(at) => {
                let level = engine.grids().get(at.grid).and_then(|g| g.level(at.z));
                level.map(|_| at).into_iter().collect()
            }
        }
    }

    fn name(self, engine: &GameEngine) -> String {
        let alert = |kind| engine.defs().alert(kind).name.clone();
        match self {
            Self::Alert(kind) => alert(kind),
            Self::Case(number) => {
                let case = engine.alert_log().open.iter().find(|c| c.number == number);
                case.map_or(String::new(), |c| alert(c.kind))
            }
            Self::Item(id) => engine.item_view(id).map_or(String::new(), |v| v.row.name),
            Self::Place(_) => "Marked place".into(),
        }
    }
}

/// When and where a way was looked for, and what was found.
type Found = ((u64, Option<Position>), WayView);

#[derive(Debug)]
struct Shown {
    target: Target,
    /// Who is led there; `None` for a mark in the free camera's view.
    who: Option<bevy_ecs::entity::Entity>,
    /// They are there: the tile stays marked until they go on.
    arrived: bool,
    way: Option<Found>,
}

/// What is shown now.
#[derive(Debug, Default)]
pub(super) struct Pointer(Option<Shown>);

impl Pointer {
    /// The view was moved by hand: a mark in it is no longer needed.
    pub fn view_moved(&mut self) {
        self.0.take_if(|s| s.who.is_none());
    }

    /// Lead nobody to alerts of `kind` any more.
    pub fn forget(&mut self, kind: AlertKind) {
        self.0.take_if(|s| s.target == Target::Alert(kind));
    }

    #[cfg(test)]
    pub fn target(&self) -> Option<Target> {
        self.0.as_ref().map(|s| s.target)
    }
}

/// Show where `target` is; possessed, a second time ends it. Returns whether
/// it is shown.
pub(super) fn show(
    target: Target,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> bool {
    let who = engine.player();
    let again = |s: &Shown| s.target == target && s.who == who && !s.arrived;
    if who.is_some() && ui.pointer.0.as_ref().is_some_and(again) {
        ui.pointer.0 = None;
        return false;
    }
    let first = target.places(engine).first().copied();
    let there = first.is_some_and(|at| who.is_some() || look_at(at, engine, backend));
    if !there {
        ui.say("That place is gone");
        return false;
    }
    ui.pointer.0 = Some(Shown {
        target,
        who,
        arrived: false,
        way: None,
    });
    true
}

/// End what is shown once it is over, and find the way for whoever is led.
fn refresh(engine: &GameEngine, backend: &mut RenderBackend, ui: &mut UiState) {
    let Some(shown) = &mut ui.pointer.0 else {
        return;
    };
    let places = shown.target.places(engine);
    let goes_on = match places.first() {
        Some(_) if shown.who != engine.player() => false,
        None => false,
        Some(&at) if shown.who.is_none() => is_in_view(at, engine, backend),
        Some(_) => shown.lead(engine, &places),
    };
    if !goes_on {
        ui.pointer.0 = None;
    }
}

fn is_in_view(at: Position, engine: &GameEngine, backend: &mut RenderBackend) -> bool {
    let (x, y) = (f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
    (engine.view_grid().id, engine.view_z()) == (at.grid, at.z)
        && camera(backend).is_none_or(|cam| cam.world_point_visible(x, y))
}

impl Shown {
    /// Find the way to the nearest of `places`. Returns whether there is
    /// still anything to show.
    fn lead(&mut self, engine: &GameEngine, places: &[Position]) -> bool {
        let here = engine.player_position();
        let key = (engine.tick_count() / EVERY, here);
        if self.way.as_ref().is_none_or(|(k, _)| *k != key) {
            self.way = engine.way_to(places).map(|way| (key, way));
        }
        let Some((_, way)) = &self.way else {
            return false;
        };
        let off = here
            .filter(|h| (h.grid, h.z) == (way.goal.grid, way.goal.z))
            .map(|h| h.x.abs_diff(way.goal.x).max(h.y.abs_diff(way.goal.y)));
        let near = match way.steps {
            Some(steps) => way.leads == Leads::There && steps <= ARRIVED,
            None => off.is_some_and(|off| usize::from(off) <= ARRIVED),
        };
        self.arrived |= near;
        !self.arrived || off.is_some_and(|off| off <= LEFT)
    }
}

/// Put the marks and the arrow on `snapshot`, under what UI comes after.
pub(super) fn push(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    refresh(engine, backend, ui);
    let (Some(shown), Some(cam)) = (&ui.pointer.0, camera(backend)) else {
        return;
    };
    let way = shown.way.as_ref().map(|(_, way)| way);
    let at = match way {
        Some(way) => Some(way.goal),
        None => shown.target.places(engine).first().copied(),
    };
    starstrata::render::selection::push_found(snapshot, engine, at, cam.zoom());
    // At the helm the display is in the way, and nobody walks.
    if let Some(way) = way.filter(|_| !shown.arrived && engine.piloting().is_none()) {
        let name = shown.target.name(engine);
        let arrow = starstrata::render::pointer::arrow(engine, cam, &name, way);
        snapshot.ui.extend(arrow);
    }
}

#[cfg(test)]
mod tests;
