//! What a hydroponics tray shows.

use super::{power, share, Button, MachineAct, MachineView, Readout, Row};
use crate::game::farming::{Chore, Growth, Strain};
use crate::game::view::{PlantView, TrayView};
use crate::render::ui::theme;
use crate::render::ui::widgets::{Ink, Rich};

fn trouble(strain: Strain) -> &'static str {
    match strain {
        Strain::Dry => "No water: it needs a green pipe under it",
        Strain::Untended => "Nobody has tended it for too long",
        Strain::Dark => "No power for its light",
        Strain::Cold => "Too cold",
        Strain::Hot => "Too hot",
        Strain::NoAir => "Too little air",
        Strain::Rotting => "Ripe and rotting: pick it",
    }
}

fn wants(chore: Option<Chore>) -> &'static str {
    match chore {
        Some(Chore::Harvest) => "picking",
        Some(Chore::Clear) => "clearing out",
        Some(Chore::Plant) => "planting",
        Some(Chore::Tend) => "tending",
        None => "nothing now",
    }
}

fn grows(out: &mut Readout, plant: &PlantView) {
    out.filled = plant.grown as u16;
    out.figure = format!("{}%", plant.grown / 10);
    out.rows.push(Row::new("GROWS", plant.name.clone()));
    out.under = match (plant.growth, plant.ripe_in) {
        (Growth::Dead, _) => "dead".to_string(),
        (Growth::Ripe, _) => format!("ripe, gives {}", plant.gives),
        (_, Some(s)) => format!("ripe in {} min", s.div_ceil(60)),
        (_, None) => "not growing".to_string(),
    };
    let row = Row::new("HEALTH", format!("{}%", plant.health / 10));
    let row = row.bar(plant.health.into(), 1000);
    out.rows.push(row.when(plant.health < 500, theme::HEAT));
    if plant.growth == Growth::Dead || !plant.strains.is_empty() {
        out.color = theme::HEAT;
    }
    if plant.growth != Growth::Dead {
        let notes = plant.strains.iter();
        let notes = notes.map(|&s| Rich::inked(trouble(s), Ink::Bad));
        out.notes.extend(notes);
    }
}

pub(super) fn tray(view: &MachineView, tray: &TrayView, near: bool) -> Readout {
    let mut out = Readout::new("HYD-1", "GROWN");
    match &tray.plant {
        Some(plant) => grows(&mut out, plant),
        None => {
            out.figure = "EMPTY".to_string();
            out.color = theme::HOLO_OFF;
        }
    }
    let row = Row::new("WATER", format!("{} ml", tray.water));
    let full = share(tray.water.into(), tray.holds.into());
    out.rows.push(row.bar(full.into(), 1000));
    out.rows.push(Row::new("WANTS", wants(tray.chore)));
    out.rows.push(power(view));
    if let Some(chore) = tray.chore.filter(|_| tray.by_hand) {
        out.keys.push(Button {
            name: chore.label().to_uppercase(),
            note: "By hand, or E at the tray".to_string(),
            does: MachineAct::Farm,
            live: near,
            main: true,
        });
    }
    let chosen = tray.sow.as_ref().map(|(id, _)| *id);
    let nothing = (None, "Nothing".to_string());
    let crops = tray
        .crops
        .iter()
        .map(|(id, name)| (Some(*id), name.clone()));
    let keys = std::iter::once(nothing).chain(crops).map(|(crop, name)| {
        let on = crop == chosen;
        Button {
            name: name.to_uppercase(),
            note: if on { "Chosen" } else { "Plant this next" }.to_string(),
            does: MachineAct::Sow(crop),
            live: near && !on,
            main: on,
        }
    });
    out.keys.extend(keys);
    out.keys.push(Button {
        name: "SAME IN THE ROW".to_string(),
        note: "All trays joined to this".to_string(),
        does: MachineAct::SowBeside,
        live: near,
        main: false,
    });
    out
}
