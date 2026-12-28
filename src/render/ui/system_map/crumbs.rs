//! Over the plot: the way in (the system, the planet, the moon) to jump
//! back out by, and at the right the zoom's buttons.

use super::camera::MapCamera;
use super::MapHit;
use crate::game::sector::BodyId;
use crate::game::view::SystemMapView;
use crate::render::ui::widgets::{button, button_width, Look};
use crate::render::ui::{theme, Rect, UiElement};

const H: i32 = 30;
const SMALL_W: i32 = 34;

/// A button: where it is, what it says and does, and whether that is what is
/// looked at.
type Button = (Rect, String, MapHit, bool);

/// Every button.
fn buttons(view: &SystemMapView, plot: Rect, cam: &MapCamera) -> Vec<Button> {
    let y = plot.y + theme::PAD;
    let mut x = plot.x + theme::PAD;
    let mut out = Vec::new();
    let path = cam.path(view, plot);
    for &id in &path {
        let Some(body) = view.body(id) else { continue };
        let says = match id {
            BodyId::SUN => format!("{} system", body.name),
            _ => body.name.clone(),
        };
        let w = button_width(&says);
        out.push((
            Rect::new(x, y, w, H),
            says,
            MapHit::Go(id),
            Some(&id) == path.last(),
        ));
        x += w + theme::GAP;
    }
    let ship = view.from.as_ref().map_or(BodyId::HOME_MOON, |s| s.by);
    let says = if view.from.is_some() { "Ship" } else { "Home" };
    let w = button_width(says);
    let mut right = plot.right() - theme::PAD;
    for (w, says, hit) in [
        (w, says, MapHit::Go(ship)),
        (SMALL_W, "+", MapHit::Zoom { closer: true }),
        (SMALL_W, "-", MapHit::Zoom { closer: false }),
    ] {
        right -= w;
        out.push((Rect::new(right, y, w, H), says.to_string(), hit, false));
        right -= theme::GAP;
    }
    out
}

pub fn hit(view: &SystemMapView, plot: Rect, cam: &MapCamera, at: (i32, i32)) -> Option<MapHit> {
    let all = buttons(view, plot, cam);
    let under = all.iter().find(|(r, ..)| r.contains(at.0, at.1));
    under.map(|(_, _, hit, _)| *hit)
}

pub fn elements(
    view: &SystemMapView,
    plot: Rect,
    cam: &MapCamera,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let all = buttons(view, plot, cam).into_iter();
    all.flat_map(|(r, says, _, on)| {
        let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
        button(r, &says, Look::on(on), hovered)
    })
    .collect()
}

/// What the buttons cover, so no name is written under them.
pub fn covers(view: &SystemMapView, plot: Rect, cam: &MapCamera) -> Vec<Rect> {
    let all = buttons(view, plot, cam);
    all.into_iter().map(|(r, ..)| r).collect()
}
