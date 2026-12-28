//! Aiming the active radar's ping on the plot: a cone from the radar toward
//! the mouse, narrower or wider with the wheel, and in words what it would
//! do.

use super::camera::MapCamera;
use super::kind;
use crate::game::sector::{apart, scan_steps, SiteKind, SiteSignature, SCANNED};
use crate::game::sensors::PingAim;
use crate::game::view::SystemMapView;
use crate::render::ui::console::see_through;
use crate::render::ui::shape::Shape;
use crate::render::ui::widgets::{Ink, Rich};
use crate::render::ui::{theme, Rect, UiElement};

/// What a notch of the wheel makes a cone wider by, in percent.
const NOTCH: u32 = 125;
/// How far off what a ping tells is said for, in map units.
const NEAR: u32 = 60;
/// What a hull or a rock throws back, about.
const USUAL: SiteSignature = SiteSignature {
    thermal: 0,
    em: 0,
    radar_rcs: 700,
};

/// The cone aiming begins with: up, a third of a half turn wide.
pub fn first_aim(view: &SystemMapView) -> PingAim {
    let (least, most) = view.ping.def.widths;
    PingAim {
        angle: 0,
        width: 60.clamp(least, most.max(least)),
    }
}

/// `aim` turned toward pixel `at`; as it was with that on the radar itself.
pub fn aim_at(
    view: &SystemMapView,
    plot: Rect,
    camera: &MapCamera,
    aim: PingAim,
    at: (i32, i32),
) -> PingAim {
    let from = camera.pixel(plot, view.ping.from);
    let (x, y) = (f64::from(at.0 - from.0), f64::from(at.1 - from.1));
    if x.hypot(y) < 4.0 {
        return aim;
    }
    let turn = x.atan2(-y) / std::f64::consts::TAU;
    let angle = (turn * 65536.0).round() as i64 as u16;
    PingAim { angle, ..aim }
}

/// `aim` wider by `notches` of the wheel, or narrower, as far as goes.
pub fn wider(view: &SystemMapView, aim: PingAim, notches: i32) -> PingAim {
    let (least, most) = view.ping.def.widths;
    let mut width = u32::from(aim.width);
    for _ in 0..notches.unsigned_abs() {
        width = match notches > 0 {
            true => (width * NOTCH).div_ceil(100),
            false => width * 100 / NOTCH,
        };
    }
    let width = width.clamp(least.into(), most.max(least).into()) as u16;
    PingAim { width, ..aim }
}

/// The cone on `plot`.
pub fn cone(view: &SystemMapView, plot: Rect, camera: &MapCamera, aim: PingAim) -> UiElement {
    let from = camera.pixel(plot, view.ping.from);
    let far = camera.long(view.ping.def.reach_of(aim.width));
    let looks = (see_through(theme::HEAT, 200), see_through(theme::HEAT, 70));
    let shape = Shape::cone(plot, (from, far), (aim.angle, aim.width as u8), looks);
    UiElement::Shape(shape)
}

/// What a ping so aimed would do, in a line.
pub fn says(view: &SystemMapView, aim: PingAim) -> Rich {
    let def = &view.ping.def;
    let reach = def.reach_of(aim.width);
    let (_, rough) = scan_steps();
    let tells = match def.points(USUAL, NEAR, aim.width) {
        SCANNED.. => "tells name and size nearby",
        got if got >= rough => "tells what kind nearby",
        _ => "only finds that something is there",
    };
    let line = format!("{} degrees wide: reaches {reach}, {tells}. ", aim.width);
    let out = Rich::from(line);
    let hears = |s: &&crate::game::view::MapSite| {
        let to = (s.coords.0 - view.ping.from.0, s.coords.1 - view.ping.from.1);
        kind(s) == Some(SiteKind::HostileOutpost)
            && !s.cleared
            && aim.covers(to)
            && apart(s.coords, view.ping.from) <= reach
    };
    match view.sites.iter().filter(hears).count() {
        0 => out,
        1 => out.ink(Ink::Warn, "A known enemy would hear it."),
        n => out.ink(Ink::Warn, &format!("{n} known enemies would hear it.")),
    }
}
