//! The system map's window: the solar system and the sites the player's side
//! knows of on a plot ([`plot`]) seen by a camera that goes from the whole of
//! it down to one moon ([`camera`]; what shows at each zoom: [`scene`]), the
//! way back out over it ([`crumbs`]), what is known of the one chosen and the drive's button at its
//! side ([`side`]), and the sensors with the radar's ping under them
//! ([`strip`]), which is aimed on the plot ([`aim`]). Laid out, drawn and hit-tested here; what a click does is
//! the window game's.

mod aim;
mod camera;
mod crumbs;
mod globe;
mod plot;
mod scene;
mod side;
mod strip;

pub use aim::{aim_at, first_aim, wider};
pub use camera::MapCamera;

use super::console::{frame, open_over};
use super::widgets::{self, Ink, Rich};
use super::{theme, Rect, UiElement};
use crate::game::defs::Defs;
use crate::game::sector::{BodyId, SectorId, SiteKind};
use crate::game::sensors::PingAim;
use crate::game::view::{MapKnown, MapSite, SystemMapView};
use crate::render::snapshot::SpriteId;
use crate::render::sprite_registry::{MapIcon, SpriteRegistry};

/// What may be chosen on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPick {
    Site(SectorId),
    /// The sun, a planet or a moon.
    Body(BodyId),
}

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// The plot, on nothing: to be dragged.
    Plot,
    /// Choose something on the plot.
    Pick(MapPick),
    /// Show where the ship is.
    Ship,
    /// Look at a body and what goes round it.
    Go(BodyId),
    /// Closer, or farther.
    Zoom {
        closer: bool,
    },
    /// Start to aim the active radar's ping, or stop.
    Aim,
    /// Send the ping the way it is aimed.
    Ping,
    /// Engage the ship's drive for the site.
    Engage(SectorId),
}

/// The map's pictures.
#[derive(Debug, Clone, Copy)]
pub struct MapIcons([SpriteId; MapIcon::ALL.len()]);

impl MapIcons {
    pub fn of(defs: &Defs) -> Self {
        let sprites = SpriteRegistry::new(defs);
        Self(MapIcon::ALL.map(|icon| sprites.map_icon(icon)))
    }

    fn get(&self, icon: MapIcon) -> SpriteId {
        self.0[icon as usize]
    }
}

/// How wide the side beside the plot is.
const SIDE_W: i32 = 350;
/// The most the window is across and down.
const MOST: (i32, i32) = (1900, 1240);
/// The least space between the window and the edges of the screen.
const AROUND: i32 = 20;

/// The parts of the window.
#[derive(Debug, Clone, Copy)]
struct Parts {
    panel: Rect,
    plot: Rect,
    side: Rect,
    strip: Rect,
}

impl Parts {
    fn of((w, h): (u32, u32)) -> Self {
        let (w, h) = (w as i32, h as i32);
        let pw = (w - 2 * AROUND).min(MOST.0);
        let ph = (h - 2 * AROUND).min(MOST.1);
        let panel = Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph);
        let (x, y) = (panel.x + theme::PAD, panel.y + theme::TITLE_H + theme::PAD);
        let tall = (ph - theme::TITLE_H - 3 * theme::PAD - strip::H).max(1);
        let plot = Rect::new(x, y, (pw - SIDE_W - 3 * theme::PAD).max(1), tall);
        let below = plot.bottom() + theme::PAD;
        Self {
            panel,
            plot,
            side: Rect::new(plot.right() + theme::PAD, y, SIDE_W, tall),
            strip: Rect::new(x, below, pw - 2 * theme::PAD, strip::H),
        }
    }
}

/// Where the plot is in a window of `win`.
pub fn map_plot(win: (u32, u32)) -> Rect {
    Parts::of(win).plot
}

/// What a site is called on the map, marked as what it is.
fn name(site: &MapSite) -> Rich {
    match &site.known {
        MapKnown::Blip => Rich::inked("Unknown contact", Ink::Site),
        MapKnown::Rough(kind) => Rich::from("Unidentified ").ink(Ink::of_site(*kind), kind.words()),
        MapKnown::Resolved { kind, name, .. } => Rich::inked(name, Ink::of_site(*kind)),
    }
}

/// What kind of site it is, once that is known.
fn kind(site: &MapSite) -> Option<SiteKind> {
    match site.known {
        MapKnown::Blip => None,
        MapKnown::Rough(kind) | MapKnown::Resolved { kind, .. } => Some(kind),
    }
}

/// The site to begin with: the nearest that is not where the ship is.
pub fn first_choice(view: &SystemMapView) -> MapPick {
    let here = view.from.as_ref().map_or(SectorId::HOME, |s| s.sector);
    let trip = view.from.as_ref().and_then(|s| s.trip.as_ref());
    if let Some(trip) = trip {
        return MapPick::Site(trip.bound_for());
    }
    let away = view.sites.iter().filter(|s| s.id != here && !s.is_orbit());
    let nearest = away.min_by_key(|s| (s.known == MapKnown::Blip, s.distance, s.id));
    MapPick::Site(nearest.map_or(here, |s| s.id))
}

/// Of what is to be seen, the one after `chosen` (`forward`) or the one
/// before, round from the last to the first.
pub fn next_choice(
    view: &SystemMapView,
    win: (u32, u32),
    (camera, chosen): (&MapCamera, MapPick),
    forward: bool,
) -> MapPick {
    let marks = scene::marks(view, Parts::of(win).plot, camera);
    let count = marks.len();
    let at = marks.iter().position(|m| m.pick == chosen);
    let next = match (at, forward) {
        (None, _) => 0,
        (Some(at), true) => at + 1,
        (Some(at), false) => at + count - 1,
    };
    marks.get(next % count.max(1)).map_or(chosen, |m| m.pick)
}

/// Where the ship would go for `pick`: the site, or an orbit round the
/// body. One under way can only turn round, whatever is picked.
pub fn target(view: &SystemMapView, pick: MapPick) -> Option<&MapSite> {
    if let Some(trip) = view.trip() {
        return view.site(trip.behind());
    }
    match pick {
        MapPick::Site(id) => view.site(id),
        MapPick::Body(id) => view.orbit(id),
    }
}

/// What of the window is at pixel `(x, y)`, with `chosen` chosen.
pub fn system_map_hit(
    view: &SystemMapView,
    win: (u32, u32),
    (camera, chosen, aim): (&MapCamera, MapPick, Option<PingAim>),
    (x, y): (i32, i32),
) -> MapHit {
    let parts = Parts::of(win);
    if !parts.panel.contains(x, y) {
        return MapHit::Outside;
    }
    if widgets::close_button(parts.panel).contains(x, y) {
        return MapHit::Close;
    }
    if strip::ping_button(parts.strip).contains(x, y) && (aim.is_some() || view.ping.check.is_ok())
    {
        return MapHit::Aim;
    }
    if side::drive_button(parts.side).contains(x, y) {
        let to = target(view, chosen).filter(|s| s.drive == Some(Ok(())));
        return to.map_or(MapHit::Panel, |s| MapHit::Engage(s.id));
    }
    if side::closer_button(parts.side).contains(x, y) {
        if let MapPick::Body(id) = chosen {
            return MapHit::Go(id);
        }
    }
    if !parts.plot.contains(x, y) {
        return MapHit::Panel;
    }
    crumbs::hit(view, parts.plot, camera, (x, y))
        .or_else(|| aim.map(|_| MapHit::Ping))
        .or_else(|| {
            let marks = scene::marks(view, parts.plot, camera);
            scene::pick_at(&marks, (x, y)).map(MapHit::Pick)
        })
        .unwrap_or(MapHit::Plot)
}

/// The window, with the ping's cone while it is aimed, what is `chosen` marked, what is under `cursor` brighter.
pub fn system_map_elements(
    view: &SystemMapView,
    icons: &MapIcons,
    win: (u32, u32),
    (camera, chosen, aim): (&MapCamera, MapPick, Option<PingAim>),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let parts = Parts::of(win);
    let title = match &view.from {
        Some(ship) if view.at_helm => format!("System map: {}'s helm", ship.name),
        _ => "System map".to_string(),
    };
    let mut out = frame(parts.panel, &title, "NAV-2", cursor);
    out.extend(plot::elements(
        view,
        icons,
        parts.plot,
        (camera, chosen, aim),
        cursor,
    ));
    out.extend(crumbs::elements(view, parts.plot, camera, cursor));
    out.extend(match chosen {
        MapPick::Site(id) => view
            .site(id)
            .map(|site| side::elements(view, site, parts.side, cursor))
            .unwrap_or_default(),
        MapPick::Body(id) => side::body_elements(view, id, parts.side, cursor),
    });
    out.push(side::hint(view, aim.is_some(), parts.side));
    out.extend(strip::elements(view, aim, parts.strip, cursor));
    out.push(UiElement::Shape(open_over(parts.panel)));
    out
}

#[cfg(test)]
mod tests;
