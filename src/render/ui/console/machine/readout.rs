//! What each kind of machine shows on its console.

mod farming;
mod helm;
mod pipes;
mod remains;
mod signals;
mod water;

use super::{MachineAct, Notes};
use crate::game::medical::Stage;
use crate::game::view::crafting::Seen;
use crate::game::view::{FuelView, MachineIs, MachineView, Patient, ScanView};
use crate::render::medical_text::hurt_lines;
use crate::render::ui::theme::{self, Rgba};
use crate::render::ui::widgets::{Ink, Rich};

/// One line: what of, how much, and a bar of it.
pub struct Row {
    pub name: &'static str,
    pub value: String,
    pub color: Rgba,
    /// How much of the bar is lit, in thousandths.
    pub filled: Option<u16>,
    pub bar: Rgba,
}

impl Row {
    fn new(name: &'static str, value: impl Into<String>) -> Self {
        Self {
            name,
            value: value.into(),
            color: theme::HOLO_BRIGHT,
            filled: None,
            bar: theme::HOLO,
        }
    }

    fn bar(self, part: u64, whole: u64) -> Self {
        Self {
            filled: Some(share(part, whole)),
            ..self
        }
    }

    /// In `color`, its bar too.
    fn color(self, color: Rgba) -> Self {
        Self {
            color,
            bar: color,
            ..self
        }
    }

    /// In `color` when `so`.
    fn when(self, so: bool, color: Rgba) -> Self {
        match so {
            true => self.color(color),
            false => self,
        }
    }

    /// How tall it is, on a small screen.
    pub fn high(&self) -> i32 {
        match self.filled {
            Some(_) => 42,
            None => 27,
        }
    }
}

/// One button.
pub struct Button {
    pub name: String,
    pub note: String,
    pub does: MachineAct,
    pub live: bool,
    /// The thing to do now.
    pub main: bool,
}

/// Everything a console shows.
pub struct Readout {
    pub tag: &'static str,
    /// The dial: how full, its colour, and its three lines.
    pub filled: u16,
    pub color: Rgba,
    pub over: &'static str,
    pub figure: String,
    pub under: String,
    /// Heartbeats a minute.
    pub pulse: Option<u16>,
    pub rows: Vec<Row>,
    pub notes: Notes,
    pub keys: Vec<Button>,
    /// More buttons, after the switch.
    later: Vec<Button>,
}

/// `part` of `whole` in thousandths.
fn share(part: u64, whole: u64) -> u16 {
    (part * 1000 / whole.max(1)).min(1000) as u16
}

/// `ticks` as "18 min" or "45 s".
fn time(ticks: u32) -> String {
    match ticks.div_ceil(10) {
        s if s >= 120 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

impl Readout {
    /// What `view` shows. `near`: whether its buttons can be pressed now.
    pub fn of(view: &MachineView, near: bool) -> Self {
        let mut out = match &view.is {
            MachineIs::Reactor {
                output,
                fuel,
                faulty,
            } => reactor(view, *output, *fuel, *faulty),
            MachineIs::Battery {
                charge,
                capacity,
                flow,
            } => battery(view, *charge, *capacity, *flow),
            MachineIs::Refinery { load, works } => refinery(view, load.as_ref(), *works),
            MachineIs::Air {
                pressure_pa,
                oxygen_pa,
                carbon_dioxide_pa,
                temperature_ck,
            } => air(
                view,
                *pressure_pa,
                (*oxygen_pa, *carbon_dioxide_pa),
                *temperature_ck,
            ),
            MachineIs::Wired(wired) => signals::readout(view, wired, near),
            MachineIs::Tray(tray) => farming::tray(view, tray, near),
            MachineIs::Helm(post) => helm::readout(post, near),
            MachineIs::Holder(holder) => remains::readout(view, holder, near),
            MachineIs::WaterTank { water, next } => water::tank(water, *next, near),
            MachineIs::Melter { water, ice, most } => water::melter(view, water, (*ice, *most)),
            MachineIs::Mover { .. } | MachineIs::Valve { .. } | MachineIs::Tank { .. } => {
                pipes::readout(view, near).unwrap_or(Self::new("", ""))
            }
            MachineIs::Bed { patient, gives } => {
                let mut out = bed(view, patient.as_ref());
                let dead = |p: &Patient| p.scan.stage == Stage::Dead;
                let alive = patient.as_ref().is_some_and(|p| !dead(p));
                let keys = gives.iter().map(|(reagent, name)| {
                    let live = near && alive && view.powered;
                    let note = match (alive, view.powered, near) {
                        (false, ..) => "Nobody to treat",
                        (_, false, _) => "No power",
                        (.., false) => "Needs someone beside it",
                        _ => "Inject a dose",
                    };
                    Button {
                        name: name.to_uppercase(),
                        note: note.to_string(),
                        does: MachineAct::Inject(*reagent),
                        live,
                        main: false,
                    }
                });
                out.keys = keys.collect();
                out
            }
        };
        if let Some(on) = view.switch {
            let valve = matches!(view.is, MachineIs::Valve { .. });
            let name = match (valve, on) {
                (true, true) => "SHUT IT",
                (true, false) => "OPEN IT",
                (false, true) => "SWITCH OFF",
                (false, false) => "SWITCH ON",
            };
            let note = match (near, on) {
                (false, _) => "Too far to reach",
                (_, true) if valve => "It is open",
                (_, false) if valve => "It is shut",
                (_, true) => "It is running",
                (_, false) => "It is off",
            };
            out.keys.push(Button {
                name: name.to_string(),
                note: note.to_string(),
                does: MachineAct::Switch(!on),
                live: near,
                main: !on,
            });
        }
        if let Some(parts) = &view.parts {
            out.notes
                .extend(parts.lines(Seen::Glance).into_iter().map(Rich::from));
        }
        if view.parts.is_some() {
            out.keys.push(Button {
                name: "CHANGE PARTS".to_string(),
                note: match near {
                    true => "Choose better ones".to_string(),
                    false => "Too far to reach".to_string(),
                },
                does: MachineAct::Parts,
                live: near,
                main: false,
            });
        }
        let later = std::mem::take(&mut out.later);
        out.keys.extend(later);
        out
    }

    fn new(tag: &'static str, over: &'static str) -> Self {
        Self {
            tag,
            filled: 0,
            color: theme::HOLO,
            over,
            figure: String::new(),
            under: String::new(),
            pulse: None,
            rows: Vec::new(),
            notes: Vec::new(),
            keys: Vec::new(),
            later: Vec::new(),
        }
    }
}

/// The network a machine is on: how loaded it is, and its batteries.
fn network(view: &MachineView) -> Vec<Row> {
    let Some(net) = view.network else {
        return vec![Row::new("NETWORK", "not connected").color(theme::HOLO_OFF)];
    };
    let (demand, supply) = (net.demand, net.supply);
    let mut out = vec![Row::new("NETWORK LOAD", format!("{demand} / {supply}"))
        .bar(demand.into(), supply.into())
        .when(demand > supply, theme::HEAT)];
    if net.storage > 0 {
        let row = Row::new("STORED", format!("{} / {}", net.stored, net.storage));
        out.push(row.bar(net.stored.into(), net.storage.into()));
    }
    out
}

/// What it draws and whether it gets it.
fn power(view: &MachineView) -> Row {
    match view.powered {
        true => Row::new("DRAWS", format!("{} power", view.draw)),
        false => Row::new("DRAWS", "no power").color(theme::BAD),
    }
}

fn reactor(view: &MachineView, output: u32, fuel: Option<FuelView>, faulty: bool) -> Readout {
    let mut out = Readout::new("PWR-1", "LOAD");
    let out_of_fuel = fuel.is_some_and(|f| f.left == 0);
    let load = view
        .network
        .map_or(0, |n| share(n.demand.into(), n.supply.into()));
    let load = if out_of_fuel { 0 } else { load };
    out.filled = load;
    out.figure = format!("{}%", load / 10);
    (out.under, out.color) = match (faulty, out_of_fuel) {
        (true, _) => ("FAULT", theme::BAD),
        (_, true) => ("OUT OF FUEL", theme::BAD),
        _ if load >= 1000 => ("FULL LOAD", theme::HEAT),
        _ => ("STABLE", theme::HOLO),
    }
    .into_parts();
    let gives = if out_of_fuel { 0 } else { output };
    out.rows.push(Row::new("OUTPUT", format!("{gives} power")));
    if let Some(fuel) = fuel {
        let row = Row::new("FUEL", format!("{} / {}", fuel.left, fuel.most));
        let row = row.bar(fuel.left.into(), fuel.most.into());
        out.rows.push(row.when(fuel.low, theme::WARN));
        if let Some(ticks) = fuel.lasts {
            let row = Row::new("LASTS", time(ticks));
            out.rows.push(row.when(fuel.low, theme::WARN));
        }
    }
    out.rows.extend(network(view));
    if faulty {
        out.notes
            .push(Rich::inked("Leaking heat: repair it", Ink::Bad));
    }
    out
}

fn battery(view: &MachineView, charge: u32, capacity: u32, flow: i64) -> Readout {
    let mut out = Readout::new("PWR-2", "CHARGE");
    out.filled = share(charge.into(), capacity.into());
    out.figure = format!("{}%", out.filled / 10);
    (out.under, out.color) = match flow.signum() {
        1 => ("CHARGING", theme::HOLO),
        -1 => ("IN USE", theme::HEAT),
        _ if charge == 0 => ("EMPTY", theme::BAD),
        _ => ("STANDING BY", theme::HOLO),
    }
    .into_parts();
    out.rows
        .push(Row::new("THIS BANK", format!("{charge} / {capacity}")));
    let sign = if flow > 0 { "+" } else { "" };
    out.rows
        .push(Row::new("ALL BANKS, FLOW", format!("{sign}{flow} power")));
    out.rows.extend(network(view));
    out
}

fn refinery(view: &MachineView, load: Option<&(String, u16, u32)>, works: bool) -> Readout {
    let mut out = Readout::new("IND-1", "REFINED");
    let done = load.map_or(0, |l| l.2);
    out.filled = share(done.into(), 100);
    out.figure = format!("{done}%");
    (out.under, out.color) = match (load, view.switch) {
        (_, Some(false)) => ("SWITCHED OFF", theme::HOLO_OFF),
        (None, _) => ("NEEDS ORE", theme::HOLO),
        (_, _) if works => ("RUNNING", theme::HEAT),
        _ => ("NO POWER", theme::BAD),
    }
    .into_parts();
    let loaded = load.map_or("empty".to_string(), |(ore, count, _)| {
        format!("{count} {ore}")
    });
    out.rows.push(Row::new("LOADED", loaded));
    // Switched off it asks for none.
    if view.switch != Some(false) {
        out.rows.push(power(view));
    }
    out.rows.extend(network(view));
    if load.is_none() {
        out.notes.push("Bring it ore: E, or an order".into());
    }
    out
}

/// What air should press with and hold, in pascals: a full gauge.
const FULL_AIR: u64 = 101_325;
const FULL_OXYGEN: u64 = 21_000;
/// Carbon dioxide this thick is bad to breathe.
const STALE: u64 = 3_000;

fn air(view: &MachineView, pressure: u64, (oxygen, stale): (u64, u64), ck: u32) -> Readout {
    let mut out = Readout::new("ENV-1", "PRESSURE");
    let kpa = |pa: u64| format!("{}.{} kPa", pa / 1000, pa % 1000 / 100);
    out.filled = share(pressure, FULL_AIR);
    out.figure = format!("{}", pressure / 1000);
    out.under = "kPa".to_string();
    if pressure < FULL_AIR / 2 {
        out.color = theme::BAD;
    }
    out.rows.push(
        Row::new("OXYGEN", kpa(oxygen))
            .bar(oxygen, FULL_OXYGEN)
            .when(oxygen < FULL_OXYGEN * 3 / 4, theme::WARN),
    );
    out.rows.push(
        Row::new("CARBON DIOXIDE", kpa(stale))
            .bar(stale, STALE)
            .when(stale > STALE / 2, theme::WARN),
    );
    let celsius = (i64::from(ck) - 27_315) / 100;
    out.rows
        .push(Row::new("TEMPERATURE", format!("{celsius} °C")));
    out.rows.push(power(view));
    out.rows.extend(network(view));
    out
}

/// How fast a heart beats, by how its body is: for show.
fn heartbeats(scan: &ScanView) -> u16 {
    match scan.stage {
        Stage::Dead => 0,
        Stage::Critical => 132,
        Stage::Hurt => 98,
        Stage::Fine => 68,
    }
}

fn bed(view: &MachineView, patient: Option<&Patient>) -> Readout {
    let mut out = Readout::new("MED-1", "HEALTH");
    out.figure = "—".to_string();
    if !view.powered {
        out.under = "NO POWER".to_string();
        out.color = theme::BAD;
        out.rows.push(power(view));
        return out;
    }
    let Some(patient) = patient else {
        out.under = "EMPTY".to_string();
        out.color = theme::HOLO_OFF;
        out.rows.push(power(view));
        out.notes.push("Nobody lies in it".into());
        return out;
    };
    let scan = &patient.scan;
    let health = i64::from(scan.health) * 100 / i64::from(scan.max.max(1));
    out.filled = (health.clamp(0, 100) * 10) as u16;
    out.figure = format!("{health}%");
    (out.under, out.color) = match scan.stage {
        Stage::Dead => ("DEAD", theme::BAD),
        Stage::Critical => ("CRITICAL", theme::BAD),
        Stage::Hurt => ("HURT", theme::WARN),
        Stage::Fine => ("FINE", theme::GOOD),
    }
    .into_parts();
    out.pulse = Some(heartbeats(scan));
    out.rows.push(Row::new("PATIENT", patient.name.clone()));
    let blood = u64::from(scan.blood) * 100 / u64::from(scan.blood_normal.max(1));
    let kind = scan.blood_type.label();
    out.rows.push(
        Row::new("BLOOD", format!("{blood}%, type {kind}"))
            .bar(blood, 100)
            .when(blood < 80, theme::WARN)
            .when(blood < 60, theme::BAD),
    );
    let sum = |f: fn(&crate::game::view::PartScan) -> u32| scan.parts.iter().map(f).sum::<u32>();
    for (name, amount) in [
        ("BRUTE", sum(|p| p.brute)),
        ("BURNS", sum(|p| p.burn)),
        ("TOXINS", scan.toxin),
        ("OXYGEN LOSS", scan.oxy),
    ] {
        let points = amount.div_ceil(100).to_string();
        let row = Row::new(name, points).bar(amount.into(), scan.max.into());
        out.rows.push(match amount {
            0 => row.color(theme::HOLO_DIM),
            _ => row.color(theme::DAMAGE),
        });
    }
    out.notes = notes_of(scan);
    out
}

/// The most lines of what is hurt.
const NOTES: usize = 5;

fn notes_of(scan: &ScanView) -> Notes {
    let mut all = hurt_lines(scan);
    let more = all.len().saturating_sub(NOTES);
    if more > 0 {
        all.truncate(NOTES - 1);
        all.push(format!("and {} more", more + 1).into());
    }
    if scan.overdosed {
        all.push(Rich::inked("OVERDOSE", Ink::Bad));
    }
    all
}

/// Words with their colour, taken apart for two fields.
trait Parts {
    fn into_parts(self) -> (String, Rgba);
}

impl Parts for (&str, Rgba) {
    fn into_parts(self) -> (String, Rgba) {
        (self.0.to_string(), self.1)
    }
}
