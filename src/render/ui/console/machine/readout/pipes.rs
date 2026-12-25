//! What moves gas, valves and gas tanks show.

use super::{power, share, Button, MachineAct, MachineIs, MachineView, Readout, Row};
use crate::game::atmosphere::Gas;
use crate::game::pipes::SetFitting;
use crate::game::view::{EndView, GasView};
use crate::game::world::TileKind;
use crate::render::ui::theme;

/// "312 kPa".
fn kpa(pa: u64) -> String {
    format!("{} kPa", (pa + 500) / 1000)
}

fn end(name: &'static str, end: &EndView) -> Row {
    match end.pressure_pa {
        Some(pa) => Row::new(name, format!("{}, {}", end.name, kpa(pa))),
        None => Row::new(name, "nothing").color(theme::HOLO_OFF),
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

/// The rows and buttons of both sides, each by its name.
fn ends(
    out: &mut Readout,
    from: (&'static str, &EndView),
    to: (&'static str, &EndView),
    near: bool,
) {
    for ((name, side), set) in [
        (from, SetFitting::From as fn(Option<u8>) -> SetFitting),
        (to, SetFitting::To),
    ] {
        out.rows.push(end(name, side));
        let other = if name == "PIPE" {
            "OTHER PIPE".into()
        } else {
            format!("PIPE {name}")
        };
        out.later.extend(join(&other, side, set, near));
    }
}

fn gauge(out: &mut Readout, pa: u64, of_kpa: u32) {
    out.filled = share(pa / 1000, of_kpa.into());
    out.figure = ((pa + 500) / 1000).to_string();
    out.under = "kPa".to_string();
}

/// What a mover calls itself and its two sides: its tag, where its gas
/// comes from and where it goes.
fn words(kind: TileKind) -> (&'static str, [&'static str; 2]) {
    match kind {
        TileKind::AirVent => ("AIR-1", ["PIPE", "ROOM"]),
        TileKind::AirIntake => ("AIR-2", ["ROOM", "PIPE"]),
        TileKind::AirSupply => ("AIR-3", ["STALE AIR", "CLEAN AIR"]),
        TileKind::GasFilter => ("PIP-4", ["BEHIND", "AHEAD"]),
        _ => ("PIP-1", ["BEHIND", "AHEAD"]),
    }
}

fn gas_name(gas: Option<Gas>) -> &'static str {
    match gas {
        Some(Gas::O2) => "oxygen",
        Some(Gas::N2) => "nitrogen",
        Some(Gas::CO2) => "carbon dioxide",
        None => "everything",
    }
}

/// The button that changes what a filter or an intake takes.
fn takes(kind: TileKind, gas: Option<Gas>, near: bool) -> Option<Button> {
    let next = match (kind, gas) {
        (TileKind::AirIntake, None) => Some(Gas::CO2),
        (TileKind::AirIntake, _) => None,
        (TileKind::GasFilter, Some(Gas::CO2)) => Some(Gas::O2),
        (TileKind::GasFilter, Some(Gas::O2)) => Some(Gas::N2),
        (TileKind::GasFilter, _) => Some(Gas::CO2),
        _ => return None,
    };
    let note = format!("Change to {}", gas_name(next));
    Some(button("TAKES", note, SetFitting::Gas(next), near))
}

fn mover(view: &MachineView, near: bool) -> Option<Readout> {
    let MachineIs::Mover {
        kind,
        from,
        to,
        gas,
        kpa: set,
        most_kpa,
        step_kpa,
    } = &view.is
    else {
        return None;
    };
    let (tag, [from_name, to_name]) = words(*kind);
    let mut out = Readout::new(tag, to_name);
    gauge(&mut out, to.pressure_pa.unwrap_or(0), *set);
    ends(&mut out, (from_name, from), (to_name, to), near);
    if gas.is_some() || *kind == TileKind::AirIntake {
        out.rows.push(Row::new("TAKES", gas_name(*gas)));
    }
    out.rows.push(Row::new("FILLS TO", format!("{set} kPa")));
    if view.switch != Some(false) {
        out.rows.push(power(view));
    } else {
        out.color = theme::HOLO_OFF;
    }
    out.later.extend(takes(*kind, *gas, near));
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
            ends(&mut out, ("BEHIND", from), ("AHEAD", to), near);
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
        _ => mover(view, near),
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
