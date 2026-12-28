//! The sensors under the map: how many there are of each kind and whether
//! they have power, who is at the console, and the active radar's ping with
//! what it costs, or, while it is aimed, what it would do.

use crate::game::sensors::PingAim;
use crate::game::view::{MapSensor, SystemMapView};
use crate::render::ui::widgets::{boxed, button, label, Ink, Look, Rich};
use crate::render::ui::{filled, theme, Align, Rect, UiElement};

const CELL_H: i32 = 34;
const PING_W: i32 = 130;
const REASON_W: i32 = 250;
/// How tall the strip is.
pub const H: i32 = CELL_H + theme::GAP + theme::BUTTON_H;

/// The ping's button, in `strip`.
pub fn ping_button(strip: Rect) -> Rect {
    let y = strip.y + CELL_H + theme::GAP;
    Rect::new(strip.x, y, PING_W, theme::BUTTON_H)
}

pub fn elements(
    view: &SystemMapView,
    aim: Option<PingAim>,
    strip: Rect,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let mut out = Vec::new();
    let cells = view.sensors.iter().map(|s| (s, state(s)));
    let cells: Vec<_> = cells.chain([(&view.consoles, console(view))]).collect();
    let n = cells.len() as i32;
    let w = strip.w as i32 / n;
    let bar = Rect::new(strip.x, strip.y, strip.w as i32, CELL_H);
    out.push(boxed(bar, theme::WELL, theme::EDGE));
    for (i, (sensor, state)) in (0..).zip(cells) {
        let r = Rect::new(strip.x + i * w, strip.y, w, CELL_H);
        let inner = r.inset(12, 0);
        if i > 0 {
            let between = Rect::new(r.x, r.y + 7, 1, CELL_H - 14);
            out.push(filled(between, theme::EDGE));
        }
        let name = sensor.name.as_str();
        let (size, dim) = (theme::SMALL, theme::TEXT_DIM);
        out.push(label(inner, Align::Left, size, dim, name));
        out.push(label(inner, Align::Right, size, theme::TEXT_OFF, state));
    }
    out.extend(ping(view, aim, strip, cursor));
    out
}

/// How many of a kind of sensor work.
fn state(sensor: &MapSensor) -> Rich {
    match (sensor.powered, sensor.built) {
        (_, 0) => "none".into(),
        (0, _) => Rich::inked("no power", Ink::Warn),
        (on, all) if on < all => Rich::inked(format!("{on} of {all} on"), Ink::Warn),
        (on, _) => Rich::inked(format!("{on} on"), Ink::Good),
    }
}

fn console(view: &SystemMapView) -> Rich {
    match state(&view.consoles) {
        _ if view.manned => Rich::inked("manned", Ink::Good),
        _ if view.consoles.powered > 0 => "nobody there".into(),
        state => state,
    }
}

/// The button, what a ping costs, and why there can't be one now.
fn ping(
    view: &SystemMapView,
    aim: Option<PingAim>,
    strip: Rect,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let r = ping_button(strip);
    let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
    let look = match view.ping.check {
        _ if aim.is_some() => Look::On,
        Ok(_) => Look::Caution,
        Err(_) => Look::Off,
    };
    let name = if aim.is_some() {
        "Stop aiming"
    } else {
        "Aim a ping"
    };
    let mut out = button(r, name, look, hovered);
    let from = r.right() + theme::PAD;
    let line = Rect::new(from, r.y, strip.right() - from, r.h as i32);
    let cost = match aim {
        Some(aim) => super::aim::says(view, aim),
        None => Rich::from(format!("Burst of {} power. ", view.ping.def.power_spike))
            .ink(Ink::Warn, "Enemies in its cone hear it."),
    };
    let costs = Rect {
        w: line.w.saturating_sub(REASON_W as u32),
        ..line
    };
    out.push(label(
        costs,
        Align::Left,
        theme::SMALL,
        theme::TEXT_DIM,
        cost,
    ));
    let why = match view.ping.check {
        Ok(_) if aim.is_some() => "Wheel: width    Click: send".to_string(),
        Ok(_) => "Ready".to_string(),
        Err(_) if view.ping.wait > 0 => {
            format!("Cooling down: {} s", view.ping.wait.div_ceil(10))
        }
        Err(why) => why.to_string(),
    };
    let ends = Rect::new(costs.right(), line.y, REASON_W, line.h as i32);
    let (size, dim) = (theme::SMALL, theme::TEXT_DIM);
    out.push(label(ends, Align::Right, size, dim, why));
    out
}
