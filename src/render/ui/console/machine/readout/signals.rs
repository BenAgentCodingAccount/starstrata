//! What things on signal wires show: what they send or go by, and the
//! buttons that set it.

use super::{Button, Readout, Row};
use crate::game::signals::{Op, Sense, SetWired, SENDERS};
use crate::game::view::{MachineView, WiredView};
use crate::game::world::TileKind;
use crate::render::ui::console::machine::MachineAct;
use crate::render::ui::theme;

fn button(name: &str, note: String, does: SetWired, live: bool) -> Button {
    Button {
        name: name.into(),
        note,
        does: MachineAct::Wire(does),
        live,
        main: false,
    }
}

/// What a sensor reads, in words, and in what.
fn sense_name(sense: Sense) -> (&'static str, &'static str) {
    match sense {
        Sense::Pressure => ("Air pressure", "kPa"),
        Sense::Oxygen => ("Oxygen in the air", "per 1000"),
        Sense::CarbonDioxide => ("Carbon dioxide", "per 1000"),
        Sense::Temperature => ("Temperature", "\u{b0}C"),
        Sense::People => ("People close by", "people"),
        Sense::Pipe => ("Pipe pressure", "kPa"),
        Sense::Batteries => ("Battery charge", "%"),
    }
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Above => "above",
        Op::Below => "below",
        Op::Equal => "exactly",
    }
}

/// The one after `now` of `all`, round and round.
fn next<T: Copy + PartialEq>(all: &[T], now: T) -> T {
    let i = all.iter().position(|&t| t == now).unwrap_or(0);
    all[(i + 1) % all.len()]
}

/// The row of the wire it uses, and the button for another where there are
/// more. What goes by a wire can also be told to go by none.
fn wire(out: &mut Readout, view: &WiredView, near: bool) {
    let sends = SENDERS.contains(&view.kind);
    let used = view.uses.and_then(|i| view.wires.get(i));
    let name = if sends { "SENDS ON" } else { "GOES BY" };
    let says = match (used, view.wires.is_empty()) {
        (Some(wire), _) => wire.name.clone(),
        (None, true) => "no wire here".into(),
        (None, false) => "no wire".into(),
    };
    let row = Row::new(name, says);
    out.rows.push(row.when(used.is_none(), theme::HOLO_OFF));
    if let Some(wire) = used {
        let value = wire.value.to_string();
        out.rows.push(Row::new("ON THE WIRE", value));
    }
    let mut layers: Vec<u8> = view.wires.iter().map(|w| w.layer).collect();
    if !sends {
        layers.push(0);
    }
    if layers.len() > 1 {
        let to = next(&layers, used.map_or(0, |w| w.layer));
        let to_name = view.wires.iter().find(|w| w.layer == to);
        let note = to_name.map_or("Go by no wire".into(), |w| format!("Use the {}", w.name));
        let does = match sends {
            true => SetWired::Sends(Some(to)),
            false => SetWired::Reads(Some(to)),
        };
        out.later.push(button("OTHER WIRE", note, does, near));
    }
}

/// The buttons that change the number, now `number`.
fn numbers(out: &mut Readout, number: i32, most: i32, near: bool) {
    for (name, by) in [("- 10", -10), ("- 1", -1), ("+ 1", 1), ("+ 10", 10)] {
        let to = (number + by).clamp(-most, most);
        let note = format!("Make it {to}");
        let live = near && to != number;
        out.later
            .push(button(name, note, SetWired::Number(to), live));
    }
}

/// What a thing does when its rule holds, and when it does not.
fn does(kind: TileKind) -> [&'static str; 2] {
    match kind {
        TileKind::Door | TileKind::PipeValve => ["Open", "Shut"],
        TileKind::Airlock => ["Unsealed", "Sealed"],
        _ => ["On", "Off"],
    }
}

fn sender(view: &WiredView, near: bool) -> Readout {
    let set = &view.set;
    let mut out = match view.kind {
        TileKind::SignalButton => Readout::new("SIG-1", "SENDS NOW"),
        TileKind::SignalSwitch => Readout::new("SIG-2", "SENDS NOW"),
        _ => Readout::new("SIG-3", "READS"),
    };
    out.figure = set.out.to_string();
    out.filled = if set.out == 0 { 0 } else { 1000 };
    match view.kind {
        TileKind::SignalSensor => {
            let (name, unit) = sense_name(set.sense);
            out.under = unit.into();
            out.rows.push(Row::new("WATCHES", name));
            let to = next(view.senses, set.sense);
            let note = sense_name(to).0.to_string();
            out.keys
                .push(button("WATCH NEXT", note, SetWired::Sense(to), near));
        }
        kind => {
            let when = match kind {
                TileKind::SignalButton => "WHEN PRESSED",
                _ => "WHILE ON",
            };
            out.rows.push(Row::new(when, set.gives().to_string()));
            if kind == TileKind::SignalButton {
                let note = "Send it for a second".to_string();
                let mut press = button("PRESS", note, SetWired::Press, near);
                press.main = true;
                out.keys.push(press);
            }
        }
    }
    wire(&mut out, view, near);
    if view.kind != TileKind::SignalSensor {
        numbers(&mut out, set.gives(), view.most, near);
    }
    out
}

/// The rule of what goes by a wire.
fn rule(view: &WiredView, near: bool) -> Readout {
    let set = &view.set;
    let mut out = Readout::new("SIG-5", "ON THE WIRE");
    let used = view.uses.and_then(|i| view.wires.get(i));
    let value = used.map_or(0, |w| w.value);
    let holds = used.is_some() && set.op.holds(value, set.number);
    out.figure = value.to_string();
    out.filled = if holds { 1000 } else { 0 };
    let [yes, no] = does(view.kind);
    out.under = if holds { yes } else { no }.into();
    wire(&mut out, view, near);
    let when = format!("{} {}", op_name(set.op), set.number);
    out.rows.push(Row::new(yes_when(yes), when));
    out.rows.push(Row::new("OTHERWISE", no));
    let to = next(&Op::ALL, set.op);
    let note = format!("{yes} when {} {}", op_name(to), set.number);
    out.keys.push(button("RULE", note, SetWired::Op(to), near));
    numbers(&mut out, set.number, view.most, near);
    out
}

fn yes_when(yes: &str) -> &'static str {
    match yes {
        "Open" => "OPEN WHEN",
        "Unsealed" => "UNSEALED WHEN",
        _ => "ON WHEN",
    }
}

/// What `view`, on signal wires, shows.
pub(super) fn readout(machine: &MachineView, view: &WiredView, near: bool) -> Readout {
    let sends = SENDERS.contains(&view.kind);
    let mut out = if sends {
        sender(view, near)
    } else {
        rule(view, near)
    };
    if machine.switch == Some(false) {
        out.color = theme::HOLO_OFF;
    }
    out
}
