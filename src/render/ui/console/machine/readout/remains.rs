//! What morgue trays, incinerators and ejection chutes show, and what is
//! done with them by hand: each drawer slid out and in, the others loaded
//! and set off.

use super::{power, share, Button, MachineAct, MachineView, Readout, Row};
use crate::game::remains::holder::{HolderAct, Kind};
use crate::game::view::{DrawerView, HolderView};
use crate::render::ui::theme;
use crate::render::ui::widgets::{Ink, Rich};

/// The things named in a row before the rest are only counted.
const NAMED: usize = 2;

pub(super) fn readout(view: &MachineView, holder: &HolderView, near: bool) -> Readout {
    match holder.kind {
        Kind::Drawers => drawers(holder, near),
        Kind::Incinerator => incinerator(view, holder, near),
        Kind::Chute => chute(view, holder, near),
    }
}

/// `names`, all but the first few only counted.
fn listed(names: &[String]) -> String {
    let named = names.iter().take(NAMED).cloned().collect::<Vec<_>>();
    match names.len().saturating_sub(NAMED) {
        0 => named.join(", "),
        more => format!("{} and {more} more", named.join(", ")),
    }
}

/// How long someone has lain there, by the ship's clock.
fn lain(ticks: u64) -> String {
    const HOUR: u64 = 600;
    match ticks / HOUR {
        0 => "just now".to_string(),
        h if h < 48 => format!("{h} h"),
        h => format!("{} days", h / 24),
    }
}

/// Who and what is in `slot`.
fn contents(slot: &DrawerView) -> Option<String> {
    let things = (!slot.things.is_empty()).then(|| listed(&slot.things));
    match (&slot.who, things) {
        (Some(who), _) => Some(who.clone()),
        (None, things) => things,
    }
}

fn button(name: impl Into<String>, note: &str, act: HolderAct, live: bool) -> Button {
    Button {
        name: name.into(),
        note: note.to_string(),
        does: MachineAct::Holder(act),
        live,
        main: false,
    }
}

/// What would go in: what lies in front or is pulled up to it.
fn before(holder: &HolderView) -> Row {
    match holder.before.is_empty() {
        true => Row::new("IN FRONT OF IT", "nothing").color(theme::HOLO_OFF),
        false => Row::new("IN FRONT OF IT", listed(&holder.before)),
    }
}

const FAR: &str = "Needs someone at its front";

fn drawers(holder: &HolderView, near: bool) -> Readout {
    const NAMES: [&str; 6] = [
        "DRAWER 1", "DRAWER 2", "DRAWER 3", "DRAWER 4", "DRAWER 5", "DRAWER 6",
    ];
    let mut out = Readout::new("MED-6", "IN USE");
    let used = holder
        .slots
        .iter()
        .filter(|s| contents(s).is_some())
        .count();
    let all = holder.slots.len();
    out.filled = share(used as u64, all as u64);
    out.figure = format!("{used} / {all}");
    let (under, color) = match (holder.open.is_some(), used == all) {
        (true, _) => ("DRAWER OUT", theme::HEAT),
        (_, true) => ("FULL", theme::WARN),
        _ => ("COLD", theme::HOLO),
    };
    (out.under, out.color) = (under.to_string(), color);
    for (i, (slot, name)) in holder.slots.iter().zip(NAMES).enumerate() {
        let out_now = holder.open == Some(i as u8);
        let row = match contents(slot) {
            _ if out_now => Row::new(name, "out").color(theme::HEAT),
            None => Row::new(name, "free").color(theme::HOLO_OFF),
            Some(what) => Row::new(name, format!("{what}, {}", lain(slot.lain))),
        };
        out.rows.push(row);
        if slot.who.is_some() {
            let on = [&slot.wears[..], &slot.things[..]].concat();
            let on = match on.is_empty() {
                true => "nothing on them".to_string(),
                false => listed(&on),
            };
            out.rows
                .push(Row::new("  STILL HAS", on).color(theme::HOLO));
        }
        let what = contents(slot);
        let note = match (near, out_now) {
            (false, _) => FAR,
            (_, true) => "What lies in front goes in",
            _ if what.is_some() => "Lays out what is in it",
            _ => "Then bring a body to it",
        };
        out.keys.push(match out_now {
            true => Button {
                main: true,
                ..button(format!("SLIDE IN {}", i + 1), note, HolderAct::Shut, near)
            },
            false => button(
                format!("SLIDE OUT {}", i + 1),
                note,
                HolderAct::Open(i as u8),
                near,
            ),
        });
    }
    out.rows.push(before(holder));
    out
}

/// What the incinerator and the chute have in common.
fn chamber(mut out: Readout, view: &MachineView, holder: &HolderView, near: bool) -> Readout {
    let slot = holder.slots.first().cloned().unwrap_or_default();
    let what = contents(&slot);
    if let Some((left, of)) = holder.left {
        out.filled = share(u64::from(of - left.min(of)), of.into());
        out.figure = super::time(left.into());
    } else {
        out.filled = 0;
        out.figure = if what.is_some() { "LOADED" } else { "EMPTY" }.to_string();
    }
    let row = Row::new("IN IT", what.clone().unwrap_or("nothing".to_string()));
    let off = what.is_none();
    out.rows.push(row.when(off, theme::HOLO_OFF));
    let on = [&slot.wears[..], &slot.things[..]].concat();
    if slot.who.is_some() && !on.is_empty() {
        out.rows
            .push(Row::new("GOES WITH IT", listed(&on)).color(theme::WARN));
    }
    out.rows.push(before(holder));
    out.rows.push(power(view));
    let idle = holder.left.is_none();
    let note = |ok: &'static str| match (near, idle) {
        (false, _) => FAR,
        (_, false) => "It is at work",
        _ => ok,
    };
    let puts = !holder.before.is_empty();
    let into = match puts {
        true => note("What lies in front of it"),
        false => note("Bring something to it first"),
    };
    let full = what.is_some();
    out.keys = vec![
        button("PUT IN", into, HolderAct::Load, near && idle && puts),
        button(
            "TAKE OUT",
            note("All of it"),
            HolderAct::Unload,
            near && idle && full,
        ),
    ];
    out
}

fn incinerator(view: &MachineView, holder: &HolderView, near: bool) -> Readout {
    let mut out = Readout::new("IND-4", "FURNACE");
    (out.under, out.color) = match (holder.fault, holder.left) {
        (Some(_), _) => ("NO POWER".to_string(), theme::BAD),
        (_, Some(_)) => ("BURNING".to_string(), theme::HEAT),
        _ => ("COLD".to_string(), theme::HOLO),
    };
    let mut out = chamber(out, view, holder, near);
    let loaded = holder.slots.iter().any(|s| contents(s).is_some());
    let ready = near && loaded && holder.left.is_none() && holder.fault.is_none();
    let note = match (holder.left, loaded) {
        (Some(_), _) => "It is at work",
        (_, true) => "Nothing is left of it",
        _ => "Nothing is in it",
    };
    out.keys.insert(
        0,
        Button {
            main: ready,
            ..button("BURN", holder.fault.unwrap_or(note), HolderAct::Run, ready)
        },
    );
    // From anywhere: crew see to it when they are free.
    let raiders = match holder.strangers {
        0 => "No dead enemies lie about".to_string(),
        1 => "1 lies about. Crew do it".to_string(),
        n => format!("{n} lie about. Crew do it"),
    };
    for (name, strip, note) in [
        ("STRIP & BURN RAIDERS", true, raiders.clone()),
        (
            "BURN ALL RAIDERS",
            false,
            match holder.strangers {
                0 => raiders,
                _ => "Their things burn too!".to_string(),
            },
        ),
    ] {
        out.keys.push(Button {
            name: name.to_string(),
            note,
            does: MachineAct::BurnAll { strip },
            live: holder.strangers > 0,
            main: false,
        });
    }
    out.notes.push("Its fumes come out in front of it".into());
    out
}

fn chute(view: &MachineView, holder: &HolderView, near: bool) -> Readout {
    let mut out = Readout::new("HULL-3", "CHUTE");
    (out.under, out.color) = match (holder.fault, holder.left) {
        (Some(_), _) => ("CAN'T FIRE".to_string(), theme::BAD),
        (_, Some(_)) => ("STAND CLEAR".to_string(), theme::HEAT),
        _ => ("READY".to_string(), theme::HOLO),
    };
    let mut out = chamber(out, view, holder, near);
    let loaded = holder.slots.iter().any(|s| contents(s).is_some());
    let free = near && holder.left.is_none() && holder.fault.is_none();
    let ready = free && (loaded || holder.captive.is_some());
    let fault = holder.fault;
    let note = match (&holder.captive, loaded) {
        _ if holder.left.is_some() => "It is at work".to_string(),
        (Some(who), _) => format!("With {who}, alive"),
        (_, true) => "It is lost for good".to_string(),
        _ => "Nothing is in it".to_string(),
    };
    out.keys.insert(
        0,
        Button {
            main: ready,
            ..button("SHOOT OUT", fault.unwrap_or(&note), HolderAct::Run, ready)
        },
    );
    let climb = fault.unwrap_or("Out you go: wear a suit");
    out.keys
        .push(button("CLIMB IN", climb, HolderAct::Climb, free));
    if let Some(why) = fault {
        out.notes.push(Rich::inked(why, Ink::Bad));
    }
    out
}
