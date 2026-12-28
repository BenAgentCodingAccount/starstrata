//! The window of what lies under one tile's floor: a line for each thing
//! laid there, in its colour, with what it carries, and a button that has
//! it taken up.

use super::console::{frame, open_over};
use super::widgets::{self, boxed, button, label, table_row, Ink, Look, Rich};
use super::{theme, Align, Rect, UiElement};
use crate::game::look::LookNetwork;
use crate::game::view::{GasView, LaidThing};
use crate::game::world::SubfloorKind;
use crate::render::ui::console::litres;

const W: i32 = 560;
const ROW_H: i32 = 56;
const TAKE_W: i32 = 100;
/// The bar in a thing's colour at the start of its line.
const BAR_W: i32 = 10;

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnderHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    TakeUp(SubfloorKind),
}

fn panel(count: usize, (w, h): (u32, u32)) -> Rect {
    let high = theme::TITLE_H + count as i32 * ROW_H + theme::PAD;
    Rect::new((w as i32 - W) / 2, (h as i32 - high) / 2, W, high)
}

fn row(panel: Rect, i: usize) -> Rect {
    let y = panel.y + theme::TITLE_H + i as i32 * ROW_H;
    let (x, w) = (panel.x + theme::PAD, W - 2 * theme::PAD);
    Rect::new(x, y, w, ROW_H - theme::GAP)
}

fn take_up(row: Rect) -> Rect {
    let x = row.right() - TAKE_W - theme::GAP;
    let y = row.y + (row.h as i32 - theme::BUTTON_H) / 2;
    Rect::new(x, y, TAKE_W, theme::BUTTON_H)
}

/// What of the window of `things` is at pixel `(x, y)`; `takes` when its
/// buttons are there.
pub fn under_floor_hit(
    things: &[LaidThing],
    takes: bool,
    win: (u32, u32),
    (x, y): (i32, i32),
) -> UnderHit {
    let panel = panel(things.len(), win);
    if !panel.contains(x, y) {
        return UnderHit::Outside;
    }
    if widgets::close_button(panel).contains(x, y) {
        return UnderHit::Close;
    }
    let mut rows = things.iter().enumerate().filter(|_| takes);
    rows.find(|&(i, _)| take_up(row(panel, i)).contains(x, y))
        .map_or(UnderHit::Panel, |(_, t)| UnderHit::TakeUp(t.kind))
}

/// What a thing carries, in words.
fn says(thing: &LaidThing) -> Rich {
    if thing.kind.signal_layer().is_some() {
        return format!("Carries {}", thing.signal.unwrap_or(0)).into();
    }
    match (thing.kind.pipe_layer(), thing.gas) {
        (None, _) => carries(thing.network),
        (_, Some(gas)) => holds(&gas),
        _ => "Empty".into(),
    }
}

/// What is in a pipe: its water, how hard its gas presses, then each gas
/// there is.
fn holds(gas: &GasView) -> Rich {
    let names = ["oxygen", "nitrogen", "carbon dioxide"];
    let parts = names.iter().zip(gas.parts).filter(|(_, part)| *part >= 5);
    let parts = parts.map(|(name, part)| format!("  ·  {name} {}%", (part + 5) / 10));
    let parts: String = parts.collect();
    let mut says = Vec::new();
    if gas.water > 0 {
        says.push(format!("water {}", litres(gas.water)));
    }
    if gas.pressure_pa > 0 {
        says.push(format!("{} kPa{parts}", gas.pressure_pa.div_ceil(1000)));
    }
    match says.is_empty() {
        true => "Empty".into(),
        false => says.join("  ·  ").into(),
    }
}

/// What a cable's network carries, in words.
fn carries(network: Option<LookNetwork>) -> Rich {
    let Some(net) = network else {
        return "Joined to nothing".into();
    };
    if net.supply == 0 && net.stored == 0 {
        return Rich::inked("No power on it", Ink::Warn);
    }
    let used = format!("{} of {} power used", net.demand, net.supply);
    let used = match net.demand > net.supply {
        true => Rich::inked(used, Ink::Warn),
        false => used.into(),
    };
    match net.storage {
        0 => used,
        most => used.plain(&format!("  ·  batteries {}/{most}", net.stored)),
    }
}

/// The window, `takes` with a button on each line to have it taken up;
/// what is under `cursor` brighter.
pub fn under_floor_elements(
    things: &[LaidThing],
    takes: bool,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let panel = panel(things.len(), win);
    let mut out = frame(panel, "Under the floor", "SUB-0", cursor);
    for (i, thing) in things.iter().enumerate() {
        let r = row(panel, i);
        out.extend(table_row(r, i, false, false));
        let (red, green, blue) = thing.color;
        let bar = Rect::new(r.x + 8, r.y + 8, BAR_W, r.h as i32 - 16);
        out.push(boxed(bar, (red, green, blue, 255), theme::EDGE));
        let x = bar.right() + 12;
        let half = r.h as i32 / 2;
        let words = |y| Rect::new(x, y, r.right() - x - TAKE_W - 2 * theme::GAP, half - 2);
        let (top, low) = (words(r.y + 2), words(r.y + half));
        let name = thing.name.as_str();
        out.push(label(top, Align::Left, theme::BODY, theme::TEXT, name));
        let dim = theme::TEXT_DIM;
        let says = says(thing);
        out.push(label(low, Align::Left, theme::SMALL, dim, says));
        if takes {
            let at = take_up(r);
            let hovered = cursor.is_some_and(|(x, y)| at.contains(x, y));
            out.extend(button(at, "Take up", Look::Normal, hovered));
        }
    }
    out.push(UiElement::Shape(open_over(panel)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: (u32, u32) = (1280, 720);

    fn thing(kind: SubfloorKind, network: Option<LookNetwork>) -> LaidThing {
        LaidThing {
            kind,
            name: "Cable".into(),
            color: (1, 2, 3),
            network,
            gas: None,
            signal: None,
        }
    }

    #[test]
    fn a_pipe_says_what_is_in_it() {
        let mut pipe = thing(SubfloorKind::Pipe2, None);
        assert_eq!(*says(&pipe), *"Empty");
        pipe.gas = Some(GasView {
            pressure_pa: 311_500,
            temperature_ck: 29_315,
            parts: [210, 788, 2],
            water: 0,
        });
        assert_eq!(*says(&pipe), *"312 kPa  ·  oxygen 21%  ·  nitrogen 79%");
        pipe.gas = Some(GasView {
            pressure_pa: 0,
            temperature_ck: 0,
            parts: [0; 3],
            water: 12_340,
        });
        assert_eq!(*says(&pipe), *"water 12.3 l");
    }

    #[test]
    fn each_line_has_its_own_button_when_there_are_any() {
        let things = [SubfloorKind::Cable, SubfloorKind::Cable3].map(|k| thing(k, None));
        for (i, t) in things.iter().enumerate() {
            let at = take_up(row(panel(2, WIN), i)).centre();
            let hit = |takes| under_floor_hit(&things, takes, WIN, at);
            assert_eq!(hit(true), UnderHit::TakeUp(t.kind));
            assert_eq!(hit(false), UnderHit::Panel);
        }
        assert_eq!(
            under_floor_hit(&things, true, WIN, (1, 1)),
            UnderHit::Outside
        );
    }

    #[test]
    fn a_cable_says_what_it_carries() {
        let net = |supply, storage| LookNetwork {
            index: 0,
            supply,
            demand: 30,
            stored: 5,
            storage,
        };
        assert_eq!(*carries(None), *"Joined to nothing");
        assert_eq!(*carries(Some(net(40, 0))), *"30 of 40 power used");
        let both = carries(Some(net(20, 9)));
        assert_eq!(*both, *"30 of 20 power used  ·  batteries 5/9");
        assert_eq!(both.words().len(), 1, "too little stands out");
    }
}
