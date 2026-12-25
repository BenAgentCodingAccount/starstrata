//! What things on signal wires show: what they send or go by, and the
//! buttons that set it.

use super::{Button, Readout, Row};
use crate::game::signals::{Op, Sense, SetWired, SENDERS};
use crate::game::view::{MachineView, WireView, WiredView};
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
        Sense::Water => ("Water", "%"),
    }
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Above => "above",
        Op::Below => "below",
        Op::Equal => "exactly",
        Op::Unlike => "anything but",
        Op::Add => "plus",
        Op::Subtract => "minus",
        Op::Multiply => "times",
        Op::Divide => "divided by",
        Op::Both => "and also",
        Op::Either => "or else",
        Op::Hold => "holds until",
        Op::Wait => "for ticks",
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

/// The buttons that change a number, now `number`: by one, and by a digit.
/// `of` names it where there is another.
fn numbers(
    out: &mut Readout,
    (of, number, most): (&str, i32, i32),
    set: fn(i32) -> SetWired,
    near: bool,
) {
    let tens = number.saturating_mul(10);
    for (name, to) in [
        ("- 1", number - 1),
        ("+ 1", number + 1),
        ("x 10", tens),
        ("/ 10", number / 10),
    ] {
        let to = to.clamp(-most, most);
        let note = format!("Make it {to}");
        let live = near && to != number;
        let name = format!("{of}{name}");
        out.later.push(button(&name, note, set(to), live));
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
        let it = ("", set.gives(), view.most);
        numbers(&mut out, it, SetWired::Gives, near);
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
    let to = next(&Op::RULES, set.op);
    let note = format!("{yes} when {} {}", op_name(to), set.number);
    out.keys.push(button("RULE", note, SetWired::Op(to), near));
    numbers(
        &mut out,
        ("", set.number, view.most),
        SetWired::Number,
        near,
    );
    out
}

fn yes_when(yes: &str) -> &'static str {
    match yes {
        "Open" => "OPEN WHEN",
        "Unsealed" => "UNSEALED WHEN",
        _ => "ON WHEN",
    }
}

/// A logic box: what comes in behind, what it does, what goes out ahead.
fn logic(view: &WiredView, near: bool) -> Readout {
    let set = &view.set;
    let mut out = Readout::new("SIG-4", "SENDS NOW");
    out.figure = set.out.to_string();
    out.filled = if set.out == 0 { 0 } else { 1000 };
    let (a, b) = view.numbers.unwrap_or_default();
    let name = |wires: &[WireView], i: Option<usize>| {
        let wire = i.and_then(|i| wires.get(i));
        wire.map_or("no wire".to_string(), |w| w.name.clone())
    };
    let first = format!("{a}, {}", name(&view.wires, view.uses));
    out.rows.push(Row::new("FROM BEHIND", first));
    out.rows.push(Row::new("DOES", op_name(set.op)));
    let of_second = |layer: u8| view.wires.iter().position(|w| w.layer == layer);
    let second = match set.second {
        Some(layer) => format!("{b}, {}", name(&view.wires, of_second(layer))),
        None => b.to_string(),
    };
    out.rows.push(Row::new("WITH", second));
    let asks = set.op.sum(0, 0).is_none();
    if asks {
        out.rows
            .push(Row::new("SENDS FOR YES", set.gives().to_string()));
    }
    let ahead = name(&view.out, view.out_uses);
    out.rows.push(Row::new("AHEAD ON", ahead));

    let to = next(&Op::ALL, set.op);
    let note = format!("... {}", op_name(to));
    out.keys
        .push(button("DO NEXT", note, SetWired::Op(to), near));
    let others = |wires: &[WireView], uses: Option<usize>| {
        let i = uses.map_or(0, |i| i + 1) % wires.len().max(1);
        wires.get(i).filter(|_| wires.len() > 1).cloned()
    };
    if let Some(wire) = others(&view.wires, view.uses) {
        let does = SetWired::Reads(Some(wire.layer));
        out.keys.push(button("OTHER BEHIND", wire.name, does, near));
    }
    if let Some(wire) = others(&view.out, view.out_uses) {
        let does = SetWired::Sends(Some(wire.layer));
        out.keys.push(button("OTHER AHEAD", wire.name, does, near));
    }
    // With: its own number, then each wire behind it.
    let after = match set.second.and_then(of_second) {
        None if set.second.is_some() => None,
        None => view.wires.first(),
        Some(i) => view.wires.get(i + 1),
    };
    let note = after.map_or("Its own number".to_string(), |w| w.name.clone());
    let does = SetWired::Second(after.map(|w| w.layer));
    let live = near && (after.is_some() || set.second.is_some());
    out.keys.push(button("WITH NEXT", note, does, live));
    if set.second.is_none() {
        let it = ("WITH ", set.number, view.most);
        numbers(&mut out, it, SetWired::Number, near);
    }
    if asks {
        let it = ("SEND ", set.gives(), view.most);
        numbers(&mut out, it, SetWired::Gives, near);
    }
    out
}

/// What `view`, on signal wires, shows.
pub(super) fn readout(machine: &MachineView, view: &WiredView, near: bool) -> Readout {
    let mut out = match view.kind {
        TileKind::LogicBox => logic(view, near),
        kind if SENDERS.contains(&kind) => sender(view, near),
        _ => rule(view, near),
    };
    if machine.switch == Some(false) {
        out.color = theme::HOLO_OFF;
    }
    out
}
