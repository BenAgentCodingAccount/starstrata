//! What ice melters and water tanks show.

use super::{power, share, Button, MachineAct, MachineView, Readout, Row};
use crate::game::pipes::SetFitting;
use crate::game::view::WaterView;
use crate::render::ui::console::litres;
use crate::render::ui::theme;

/// The dial: how full of water it all is.
fn gauge(tag: &'static str, water: &WaterView) -> Readout {
    let mut out = Readout::new(tag, "WATER");
    out.filled = share(water.ml, water.capacity);
    out.figure = litres(water.ml);
    out.under = format!("of {}", litres(water.capacity));
    let pipe = water.pipe.clone();
    let row = Row::new("PIPE", pipe.clone().unwrap_or("no pipe".to_string()));
    let color = if pipe.is_none() {
        theme::HOLO_OFF
    } else {
        row.color
    };
    out.rows.push(row.color(color));
    out
}

pub(super) fn tank(water: &WaterView, next: Option<Option<u8>>, near: bool) -> Readout {
    let mut out = gauge("WAT-2", water);
    let on = water.pipe.clone().unwrap_or("no pipe".to_string());
    out.keys.extend(next.map(|next| Button {
        name: "OTHER PIPE".to_string(),
        note: format!("Now {on}"),
        does: MachineAct::Set(SetFitting::From(next)),
        live: near,
        main: false,
    }));
    out
}

pub(super) fn melter(view: &MachineView, water: &WaterView, (ice, most): (u32, u32)) -> Readout {
    let mut out = gauge("WAT-1", water);
    let full = share(ice.into(), most.into());
    let row = Row::new("ICE IN IT", format!("{} of water", litres(ice.into())));
    out.rows.push(row.bar(full.into(), 1000));
    if view.switch != Some(false) {
        out.rows.push(power(view));
    } else {
        out.color = theme::HOLO_OFF;
    }
    out
}
