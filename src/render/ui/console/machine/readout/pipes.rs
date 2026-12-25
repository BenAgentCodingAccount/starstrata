//! What pumps, valves and gas tanks show.

use super::{power, share, Button, MachineAct, MachineIs, MachineView, Readout, Row};
use crate::game::pipes::SetFitting;
use crate::game::view::{EndView, GasView};
use crate::render::ui::theme;

/// "312 kPa".
fn kpa(pa: u64) -> String {
    format!("{} kPa", pa / 1000)
}

fn end(name: &'static str, end: &EndView) -> Row {
    match end.pressure_pa {
        Some(pa) => Row::new(name, format!("{}, {}", end.name, kpa(pa))),
        None => Row::new(name, "a wall").color(theme::HOLO_OFF),
    }
}

fn button(name: &str, note: String, set: SetFitting, near: bool) -> Button {
    Button {
        name: name.to_string(),
        note,
        does: MachineAct::Set(set),
        live: near,
        main: false,
    }
}

/// The button that has the side `end` join another pipe.
fn join(
    name: &str,
    end: &EndView,
    set: fn(Option<u8>) -> SetFitting,
    near: bool,
) -> Option<Button> {
    let note = format!("Now {}", end.name);
    end.next.map(|next| button(name, note, set(next), near))
}

fn ends(out: &mut Readout, from: &EndView, to: &EndView, near: bool) {
    out.rows.push(end("BEHIND", from));
    out.rows.push(end("AHEAD", to));
    out.later
        .extend(join("PIPE BEHIND", from, SetFitting::From, near));
    out.later
        .extend(join("PIPE AHEAD", to, SetFitting::To, near));
}

fn gauge(out: &mut Readout, pa: u64, of_kpa: u32) {
    out.filled = share(pa / 1000, of_kpa.into());
    out.figure = (pa / 1000).to_string();
    out.under = "kPa".to_string();
}

fn pump(view: &MachineView, near: bool) -> Option<Readout> {
    let MachineIs::Pump {
        from,
        to,
        kpa: set,
        most_kpa,
        step_kpa,
    } = &view.is
    else {
        return None;
    };
    let mut out = Readout::new("PIP-1", "AHEAD");
    gauge(&mut out, to.pressure_pa.unwrap_or(0), *set);
    ends(&mut out, from, to, near);
    out.rows.push(Row::new("FILLS TO", format!("{set} kPa")));
    if view.switch != Some(false) {
        out.rows.push(power(view));
    } else {
        out.color = theme::HOLO_OFF;
    }
    let (less, more) = (
        set.saturating_sub(*step_kpa),
        (set + step_kpa).min(*most_kpa),
    );
    for (name, to) in [("LESS", less), ("MORE", more)] {
        let live = near && to != *set;
        let note = format!("Fill to {to} kPa");
        out.keys.push(button(name, note, SetFitting::Kpa(to), live));
    }
    Some(out)
}

/// What `view`, a thing on pipes, shows.
pub(super) fn readout(view: &MachineView, near: bool) -> Option<Readout> {
    match &view.is {
        MachineIs::Valve { from, to } => {
            let mut out = Readout::new("PIP-2", "VALVE");
            let open = view.switch != Some(false);
            out.filled = if open { 1000 } else { 0 };
            out.figure = if open { "OPEN" } else { "SHUT" }.to_string();
            ends(&mut out, from, to, near);
            Some(out)
        }
        MachineIs::Tank {
            gas,
            joins,
            next,
            most_kpa,
        } => {
            let mut out = Readout::new("PIP-3", "PRESSURE");
            gauge(&mut out, gas.pressure_pa, *most_kpa);
            let on = joins.clone().unwrap_or("no pipe".to_string());
            out.rows.push(Row::new("JOINED TO", on.clone()));
            contents(&mut out, gas);
            let set = |next| {
                button(
                    "OTHER PIPE",
                    format!("Now {on}"),
                    SetFitting::From(next),
                    near,
                )
            };
            out.keys.extend(next.map(set));
            Some(out)
        }
        _ => pump(view, near),
    }
}

fn contents(out: &mut Readout, gas: &GasView) {
    let names = ["OXYGEN", "NITROGEN", "CARBON DIOXIDE"];
    for (name, part) in names.into_iter().zip(gas.parts) {
        let value = format!("{}.{}%", part / 10, part % 10);
        out.rows.push(Row::new(name, value).bar(part.into(), 1000));
    }
    let celsius = (gas.temperature_ck as i64 - 27_315) / 100;
    out.rows
        .push(Row::new("TEMPERATURE", format!("{celsius} °C")));
}
