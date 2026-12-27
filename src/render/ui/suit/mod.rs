//! The suit panel: what a sealed helmet shows whoever wears it, at the top
//! left. Small indoors, with only the visor's switch; the flight dial and the
//! other modules' switches are there outside. What it shows is [`SuitView`]; a new module only needs its state
//! there and its words in [`words`].

use crate::game::view::{ModuleState, SuitFlight, SuitModule, SuitView};
use crate::render::ui::console::{see_through, Deck, Key};
use crate::render::ui::shape::Shape;
use crate::render::ui::{theme, Align, Rect, UiElement};

/// How fast the tank empties, as the window measures it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AirUse {
    /// Thousandths of a full tank a minute.
    pub per_minute: u32,
    /// Seconds until it is empty at that rate.
    pub lasts: Option<u32>,
}

/// The dial's full speed, in hundredths of a tile a second.
const FAST: u32 = 600;

struct Parts {
    panel: Rect,
    keys: [Rect; SuitModule::ALL.len()],
}

impl Parts {
    fn of(win: (u32, u32), open: bool) -> Self {
        let deck = Deck::new(win, None);
        let (m, wide) = (theme::SCREEN_MARGIN, deck.px(236));
        let (high, gap) = (deck.px(42), deck.px(6));
        let count = SuitModule::ALL.len() as i32;
        let small = deck.px(118);
        // The dial, its two lines, and the switches.
        let (first, count) = match open {
            true => (m + small + deck.px(190), count),
            false => (m + small, 1),
        };
        let tall = first - m + count * (high + gap) + deck.px(6);
        let pad = deck.px(14);
        let key = |i| {
            let y = first + i as i32 * (high + gap);
            Rect::new(m + pad, y, wide - 2 * pad, high)
        };
        Self {
            panel: Rect::new(m, m, wide, tall),
            keys: std::array::from_fn(key),
        }
    }
}

/// Whether the panel is at its full size: outside.
fn open(view: &SuitView) -> bool {
    view.flight.is_some()
}

/// The modules it has switches for now, from the top.
fn shown(view: &SuitView) -> &'static [SuitModule] {
    match open(view) {
        true => &SuitModule::ALL,
        false => &[SuitModule::Visor],
    }
}

/// Whether pixel `(x, y)` is on the panel.
pub fn covers(view: &SuitView, win: (u32, u32), (x, y): (i32, i32)) -> bool {
    Parts::of(win, open(view)).panel.contains(x, y)
}

/// The module whose switch is at pixel `(x, y)`.
pub fn module_at(view: &SuitView, win: (u32, u32), (x, y): (i32, i32)) -> Option<SuitModule> {
    let keys = Parts::of(win, open(view)).keys;
    let on = keys.iter().position(|r| r.contains(x, y))?;
    shown(view).get(on).copied()
}

/// The panel, with what is under `cursor` brighter.
pub fn elements(
    view: &SuitView,
    air_use: AirUse,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let mut deck = Deck::new(win, cursor);
    let parts = Parts::of(win, open(view));
    let tag = match (view.sealed, view.visor_open) {
        (true, _) => "SEALED",
        (false, true) => "VISOR OPEN",
        (false, false) => "NOT SEALED",
    };
    let inner = deck.pane(parts.panel, "SUIT", tag);
    air(&mut deck, view, air_use, inner);
    if let Some(flight) = &view.flight {
        dial(&mut deck, flight, inner);
    }
    for (&module, r) in shown(view).iter().zip(parts.keys) {
        let state = view.module(module);
        let look = match (module, state) {
            // Shut is how it should be: open stands out.
            (SuitModule::Visor, ModuleState::On) => Key::Ready,
            (SuitModule::Visor, _) if view.exposed => Key::Main,
            (SuitModule::Visor, _) => Key::On,
            (_, ModuleState::NotFitted | ModuleState::Waiting) => Key::Off,
            (_, ModuleState::Off) => Key::Ready,
            (_, ModuleState::On) => Key::On,
        };
        deck.key(r, words(view, module, state), look);
    }
    deck.done()
}

/// A module's name, how it stands, and its key.
fn words(
    view: &SuitView,
    module: SuitModule,
    state: ModuleState,
) -> (&'static str, &'static str, &'static str) {
    let (name, key) = match module {
        SuitModule::Visor if view.visor_open => ("VISOR: OPEN", "P"),
        SuitModule::Visor => ("VISOR: SEALED", "P"),
        SuitModule::Rcs => ("EMERGENCY RCS", "Y"),
        SuitModule::Jetpack => ("JETPACK", ""),
        SuitModule::CombatHud => ("COMBAT ARMOR HUD", ""),
    };
    let note = match (module, state) {
        (SuitModule::Visor, _) if view.visor_open && view.exposed => "NO AIR: SEAL IT NOW",
        (SuitModule::Visor, _) if view.visor_open => "breathing the air here",
        (SuitModule::Visor, _) if view.on_tank => "breathing from the tank",
        (SuitModule::Visor, _) => "tank shut (T)",
        (_, ModuleState::NotFitted) => "not fitted",
        (SuitModule::Rcs, ModuleState::Waiting) if view.visor_open => "seal the visor first",
        (SuitModule::Rcs, ModuleState::Waiting) => "once you drift free",
        (SuitModule::Rcs, ModuleState::Off) => "safe",
        (SuitModule::Rcs, ModuleState::On) => "ARMED: burns your air",
        (_, ModuleState::Waiting) => "not ready",
        (_, ModuleState::Off) => "off",
        (_, ModuleState::On) => "on",
    };
    (name, note, key)
}

/// The tank: how full it is, and how long it lasts as it is used now.
fn air(deck: &mut Deck, view: &SuitView, used: AirUse, r: Rect) {
    let left = view.tank.map(|t| t.permille());
    let color = match left {
        Some(250..) => theme::HOLO_BRIGHT,
        _ => theme::HEAT_BRIGHT,
    };
    let row = |deck: &Deck, y: i32| Rect::new(r.x, r.y + deck.px(y), r.w as i32, deck.px(20));
    let words = left.map_or("no tank".to_string(), |p| format!("{}%", p / 10));
    let at = row(deck, 0);
    deck.reading(at, "O2 TANK", &words, color);
    let bar = Rect::new(r.x, r.y + deck.px(22), r.w as i32 - deck.px(4), deck.px(9));
    let low = left.is_none_or(|p| p < 250);
    let lit = if low { theme::HEAT } else { theme::HOLO };
    deck.meter(bar, left.unwrap_or(0), lit);
    let at = row(deck, 36);
    // Breathing alone takes a twentieth of a tank a minute: more is a burn.
    let burning = used.per_minute > 100;
    let (words, color) = match (view.on_tank, used.lasts) {
        _ if view.exposed => ("NO PRESSURE".to_string(), theme::HEAT_BRIGHT),
        (false, _) if view.tank.is_some() && view.visor_open => {
            ("shut".to_string(), theme::HOLO_DIM)
        }
        (false, _) if view.tank.is_some() => ("shut".to_string(), theme::HEAT_BRIGHT),
        (true, Some(s)) => {
            let rate = format!("{}.{}%/min", used.per_minute / 10, used.per_minute % 10);
            let color = if burning {
                theme::HEAT_BRIGHT
            } else {
                theme::HOLO_BRIGHT
            };
            (format!("{rate}  {}:{:02}", s / 60, s % 60), color)
        }
        _ => ("—".to_string(), theme::HOLO_DIM),
    };
    let name = match (view.tank, view.on_tank) {
        _ if view.exposed => "UNSEALED",
        (Some(_), false) => "VALVE",
        _ if burning => "BURNING",
        _ => "USE, LEFT",
    };
    deck.reading(at, name, &words, color);
}

/// Which way they head and go, and how fast.
fn dial(deck: &mut Deck, flight: &SuitFlight, r: Rect) {
    let size = deck.px(136);
    let top = r.y + deck.px(66);
    let dial = Rect::new(r.centre().0 - size / 2, top, size, size);
    let (off, thin) = (see_through(theme::HOLO, 45), see_through(theme::HOLO, 120));
    let fast = (flight.speed.min(FAST) * 1000 / FAST) as u16;
    let gauge = Shape::arc(dial, (-130, 260), fast, theme::HEAT, off);
    deck.shape(gauge.width(20).pieces(40).glow(6));
    let ring = dial.inset(deck.px(12), deck.px(12));
    deck.shape(Shape::arc(ring, (0, 360), 0, thin, thin).width(4));
    // Where they head: a bright piece of the ring. Where they go: a hot one.
    let nose = (flight.nose as i16 - 14, 28);
    let nose = Shape::arc(ring, nose, 1000, theme::HOLO_BRIGHT, off);
    deck.shape(nose.width(16).glow(8));
    let inner = ring.inset(deck.px(7), deck.px(7));
    if let Some(course) = flight.course {
        let gone = (course as i16 - 7, 14);
        let gone = Shape::arc(inner, gone, 1000, theme::HEAT, off);
        deck.shape(gone.width(20).glow(8));
    }
    let (x, y) = dial.centre();
    let line = |deck: &Deck, dy: i32, h: i32| {
        Rect::new(x - deck.px(44), y + deck.px(dy), deck.px(88), deck.px(h))
    };
    let at = line(deck, -30, 14);
    deck.text(at, Align::Centre, 11, theme::HOLO_DIM, "TILES/S");
    let at = line(deck, -17, 30);
    let speed = format!("{}.{:02}", flight.speed / 100, flight.speed % 100);
    deck.text(at, Align::Centre, 26, theme::HOLO_BRIGHT, speed);
    let at = line(deck, 16, 14);
    let turn = match (flight.adrift, flight.turning) {
        (false, _) => "HOLDING ON",
        (true, 0) => "ADRIFT",
        (true, t) if t < 0 => "← TURNING",
        _ => "TURNING →",
    };
    deck.text(at, Align::Centre, 11, theme::HOLO, turn);
    let row = |deck: &Deck, i: i32| {
        let y = dial.bottom() + deck.px(2 + 18 * i);
        Rect::new(r.x, y, r.w as i32, deck.px(18))
    };
    let degrees = |d: Option<u16>| d.map_or("—".to_string(), |d| format!("{d:03}°"));
    let at = row(deck, 0);
    let ways = format!(
        "{} / {}",
        degrees(Some(flight.nose)),
        degrees(flight.course)
    );
    deck.reading(at, "HEAD / COURSE", &ways, theme::HOLO_BRIGHT);
    let at = row(deck, 1);
    let hull = match &flight.hull {
        Some((way, 1)) => format!("1 tile, {way:03}°"),
        Some((way, far)) => format!("{far} tiles, {way:03}°"),
        None if flight.adrift => "none near".to_string(),
        None => "in hand".to_string(),
    };
    deck.reading(at, "HULL", &hull, theme::HOLO_BRIGHT);
}

#[cfg(test)]
mod tests;
