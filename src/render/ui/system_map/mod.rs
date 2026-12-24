//! The system map's window: the sites the player's side knows of on a plot
//! ([`plot`]), what is known of the one chosen and the drive's button at its
//! side ([`side`]), and the sensors with the radar's ping under them
//! ([`strip`]). Laid out, drawn and hit-tested here; what a click does is
//! the window game's.

mod plot;
mod side;
mod strip;

use super::console::{frame, open_over};
use super::widgets::{self, Ink, Rich};
use super::{theme, Rect, UiElement};
use crate::game::defs::Defs;
use crate::game::sector::{SectorId, SiteKind};
use crate::game::view::{MapKnown, MapSite, SystemMapView};
use crate::render::snapshot::SpriteId;
use crate::render::sprite_registry::{MapIcon, SpriteRegistry};

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// Choose a site.
    Site(SectorId),
    /// Have the active radar ping.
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
/// The most the plot is across.
const PLOT_MAX: i32 = 720;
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
        let rest = theme::TITLE_H + 3 * theme::PAD + strip::H;
        let plot = (h - 2 * AROUND - rest).clamp(1, PLOT_MAX);
        let (pw, ph) = (plot + SIDE_W + 3 * theme::PAD, plot + rest);
        let panel = Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph);
        let (x, y) = (panel.x + theme::PAD, panel.y + theme::TITLE_H + theme::PAD);
        let plot = Rect::new(x, y, plot, plot);
        let below = plot.bottom() + theme::PAD;
        Self {
            panel,
            plot,
            side: Rect::new(plot.right() + theme::PAD, y, SIDE_W, plot.h as i32),
            strip: Rect::new(x, below, pw - 2 * theme::PAD, strip::H),
        }
    }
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
pub fn first_choice(view: &SystemMapView) -> SectorId {
    let here = view.from.as_ref().map_or(SectorId::HOME, |s| s.sector);
    let away = view.sites.iter().filter(|s| s.id != here);
    let nearest = away.min_by_key(|s| (s.known == MapKnown::Blip, s.distance, s.id));
    nearest.map_or(here, |s| s.id)
}

/// The site after `chosen` (`forward`) or the one before, round from the
/// last to the first, home not left out.
pub fn next_choice(view: &SystemMapView, chosen: SectorId, forward: bool) -> SectorId {
    let count = view.sites.len();
    let at = view.sites.iter().position(|s| s.id == chosen).unwrap_or(0);
    let step = if forward { 1 } else { count.saturating_sub(1) };
    let next = view.sites.get((at + step) % count.max(1));
    next.map_or(chosen, |s| s.id)
}

/// What of the window is at pixel `(x, y)`, with `chosen` chosen.
pub fn system_map_hit(
    view: &SystemMapView,
    win: (u32, u32),
    chosen: SectorId,
    (x, y): (i32, i32),
) -> MapHit {
    let parts = Parts::of(win);
    if !parts.panel.contains(x, y) {
        return MapHit::Outside;
    }
    if widgets::close_button(parts.panel).contains(x, y) {
        return MapHit::Close;
    }
    if strip::ping_button(parts.strip).contains(x, y) && view.ping.check.is_ok() {
        return MapHit::Ping;
    }
    let goes = view.site(chosen).and_then(|s| s.drive) == Some(Ok(()));
    if goes && side::drive_button(parts.side).contains(x, y) {
        return MapHit::Engage(chosen);
    }
    plot::site_at(view, parts.plot, (x, y)).map_or(MapHit::Panel, MapHit::Site)
}

/// The window, the site `chosen` marked, what is under `cursor` brighter.
pub fn system_map_elements(
    view: &SystemMapView,
    icons: &MapIcons,
    win: (u32, u32),
    chosen: SectorId,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let parts = Parts::of(win);
    let title = match &view.from {
        Some(ship) if view.at_helm => format!("System map: {}'s helm", ship.name),
        _ => "System map".to_string(),
    };
    let mut out = frame(parts.panel, &title, "NAV-2", cursor);
    out.extend(plot::elements(view, icons, parts.plot, chosen, cursor));
    if let Some(site) = view.site(chosen) {
        out.extend(side::elements(view, site, parts.side, cursor));
    }
    out.extend(strip::elements(view, parts.strip, cursor));
    out.push(UiElement::Shape(open_over(parts.panel)));
    out
}

#[cfg(test)]
mod tests;
