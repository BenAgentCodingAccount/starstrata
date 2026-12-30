//! A machine's own console: a dial with the one figure that matters, the
//! rest beside it, and what can be done as buttons along the bottom. What
//! each kind of machine shows is in `readout.rs`; it is laid out, drawn and
//! hit-tested here.

mod readout;

use self::readout::Readout;
use super::{frame, open_over, see_through, Deck, Key};
use crate::game::medical::Reagent;
use crate::game::pipes::SetFitting;
use crate::game::remains::holder::HolderAct;
use crate::game::signals::SetWired;
use crate::game::view::MachineView;
use crate::render::ui::shape::{Kind, Shape};
use crate::render::ui::widgets::{self, Rich};
use crate::render::ui::{theme, Align, Rect, UiElement};

/// What a console's button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineAct {
    Switch(bool),
    Inject(Reagent),
    /// Set a pump, valve or tank.
    Set(SetFitting),
    /// Set what is on a signal wire.
    Wire(SetWired),
    /// Have a tray grow this crop, or nothing.
    Sow(Option<u16>),
    /// Have the trays joined to it grow the same.
    SowBeside,
    /// See to the tray by hand.
    Farm,
    /// Work a morgue tray, an incinerator or an ejection chute.
    Holder(HolderAct),
    /// Have crew burn every dead enemy about, `strip`ped first or as they are.
    BurnAll {
        strip: bool,
    },
    /// Take a ship's controls, or call off whoever was sent to.
    TakeControls,
    CallOff,
    /// Choose other parts for it.
    Parts,
}

/// What of the console is at a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineHit {
    Outside,
    /// The console, on nothing that does anything.
    Panel,
    Close,
    Act(MachineAct),
}

/// The buttons to a row.
const KEYS: usize = 3;

/// Where its parts are.
struct Parts {
    panel: Rect,
    dial: Rect,
    side: Rect,
    keys: Vec<Rect>,
}

impl Parts {
    fn of(deck: &Deck, (w, h): (u32, u32), readout: &Readout) -> Self {
        let px = |v| deck.px(v);
        let lines = readout.rows.iter().map(|r| px(r.high()));
        let notes = readout.notes.len() as i32 * px(NOTE);
        let body = (lines.sum::<i32>() + notes).max(px(DIAL));
        let rows = readout.keys.len().div_ceil(KEYS) as i32;
        let pad = px(18);
        let across = px(680);
        let high = theme::TITLE_H + 2 * pad + body + rows * px(KEY + 8);
        let panel = Rect::new((w as i32 - across) / 2, (h as i32 - high) / 2, across, high);
        let top = panel.y + theme::TITLE_H + pad;
        let dial = Rect::new(panel.x + pad, top, px(DIAL), px(DIAL));
        let x = dial.right() + px(26);
        let side = Rect::new(x, top, panel.right() - pad - x, body);
        let each = (across - 2 * pad + px(8)) / KEYS as i32 - px(8);
        let key = |i: usize| {
            let (column, row) = ((i % KEYS) as i32, (i / KEYS) as i32);
            Rect::new(
                panel.x + pad + column * (each + px(8)),
                top + body + px(12) + row * px(KEY + 8),
                each,
                px(KEY),
            )
        };
        Self {
            panel,
            dial,
            side,
            keys: (0..readout.keys.len()).map(key).collect(),
        }
    }
}

const DIAL: i32 = 214;
const KEY: i32 = 46;
/// A note's line.
const NOTE: i32 = 22;

/// What the button number `n` (from 0) does, if it does anything now.
pub fn machine_key(view: &MachineView, near: bool, n: usize) -> Option<MachineAct> {
    let readout = Readout::of(view, near);
    readout.keys.get(n).filter(|k| k.live).map(|k| k.does)
}

/// What of the console is at pixel `(x, y)`. `near`: whether what is done
/// there can be done now.
pub fn machine_hit(
    view: &MachineView,
    near: bool,
    win: (u32, u32),
    (x, y): (i32, i32),
) -> MachineHit {
    let readout = Readout::of(view, near);
    let parts = Parts::of(&Deck::new(win, None), win, &readout);
    if !parts.panel.contains(x, y) {
        return MachineHit::Outside;
    }
    if widgets::close_button(parts.panel).contains(x, y) {
        return MachineHit::Close;
    }
    let on = parts.keys.iter().position(|r| r.contains(x, y));
    let key = on.map(|i| &readout.keys[i]).filter(|k| k.live);
    key.map_or(MachineHit::Panel, |k| MachineHit::Act(k.does))
}

/// The console drawn.
pub fn machine_elements(
    view: &MachineView,
    near: bool,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let readout = Readout::of(view, near);
    let mut deck = Deck::new(win, cursor);
    let parts = Parts::of(&deck, win, &readout);
    deck.extend(frame(parts.panel, &view.name, readout.tag, cursor));
    dial(&mut deck, parts.dial, &readout);
    let mut at = Rect {
        h: deck.px(20) as u32,
        ..parts.side
    };
    for row in &readout.rows {
        deck.reading(at, row.name, &row.value, row.color);
        if let Some(filled) = row.filled {
            let bar = Rect::new(at.x, at.y + deck.px(21), at.w as i32, deck.px(8));
            deck.meter(bar, filled, row.bar);
        }
        at.y += deck.px(row.high());
    }
    for note in &readout.notes {
        deck.text(at, Align::Left, 13, theme::HOLO, note.clone());
        at.y += deck.px(NOTE);
    }
    for (i, (r, key)) in parts.keys.iter().zip(&readout.keys).enumerate() {
        let look = match (key.live, key.main) {
            (false, _) => Key::Off,
            (_, true) => Key::Main,
            _ => Key::Ready,
        };
        let cap = (i + 1).to_string();
        deck.key(*r, (&key.name, &key.note, &cap), look);
    }
    deck.shape(open_over(parts.panel));
    deck.done()
}

/// The dial: a gauge, open at the bottom, round its figure, and under that
/// a heartbeat where there is a heart.
fn dial(deck: &mut Deck, r: Rect, readout: &Readout) {
    let color = readout.color;
    let faint = see_through(theme::HOLO, 0);
    let grid = Kind::Grid {
        step: deck.px(18) as u8,
    };
    let inner = r.inset(deck.px(26), deck.px(26));
    deck.shape(Shape::of(inner, grid, see_through(theme::HOLO, 34)));
    let gauge = Shape::arc(
        r,
        (-130, 260),
        readout.filled,
        color,
        see_through(theme::HOLO, 46),
    );
    let gauge = gauge.width(deck.px(9 * 4) as u8).pieces(44);
    deck.shape(gauge.glow(deck.px(8) as u8));
    let ring = r.inset(deck.px(16), deck.px(16));
    let thin = Shape::arc(ring, (0, 360), 1000, see_through(theme::HOLO, 110), faint);
    deck.shape(thin);
    let line = |deck: &Deck, down: i32, high: i32| {
        Rect::new(r.x, r.y + deck.px(down), r.w as i32, deck.px(high))
    };
    let (over, middle, under) = (line(deck, 58, 18), line(deck, 76, 46), line(deck, 122, 20));
    deck.text(over, Align::Centre, 12, theme::HOLO_DIM, readout.over);
    let bright = theme::HOLO_BRIGHT;
    deck.text(middle, Align::Centre, 34, bright, &*readout.figure);
    deck.text(under, Align::Centre, 13, color, &*readout.under);
    if let Some(rate) = readout.pulse {
        let beat = line(deck, 150, 50).inset(deck.px(34), 0);
        let beat = Shape::of(beat, Kind::Pulse { rate }, color);
        deck.shape(beat.width(6).glow(deck.px(5) as u8));
    }
}

/// Lines of words, for the readouts.
type Notes = Vec<Rich>;

#[cfg(test)]
mod tests;
