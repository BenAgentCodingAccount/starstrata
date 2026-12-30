//! A helm seen from the free camera: who is at it, and its controls to take.

use super::{Button, Parts, Readout, Row};
use crate::game::view::HelmPost;
use crate::render::ui::console::machine::MachineAct;
use crate::render::ui::theme;

pub fn readout(post: &HelmPost, near: bool) -> Readout {
    let mut out = Readout::new("NAV-1", "THRUST");
    out.filled = post.push_permille.min(1000);
    out.figure = format!("{}%", out.filled / 10);
    (out.under, out.color) = match (post.push_permille, &post.docked_to) {
        (0, _) => ("NO THRUST", theme::BAD),
        (_, Some(_)) => ("DOCKED", theme::HOLO),
        _ => ("READY", theme::HOLO),
    }
    .into_parts();
    out.rows.push(Row::new("SHIP", post.ship.clone()));
    if let Some(at) = &post.docked_to {
        out.rows.push(Row::new("DOCKED TO", at.clone()));
    }
    let nobody = post.manned.is_none();
    let who = post.manned.clone().unwrap_or("nobody".to_string());
    let who = Row::new("AT THE HELM", who).when(nobody, theme::HOLO_OFF);
    out.rows.push(who);
    let (name, note, does) = match (&post.coming, &post.manned) {
        (Some(who), _) => (
            "CALL IT OFF",
            format!("{who} is on the way"),
            MachineAct::CallOff,
        ),
        (None, Some(who)) => (TAKE, format!("Fly through {who}"), MachineAct::TakeControls),
        (None, None) => (
            TAKE,
            "Sends the nearest crew".to_string(),
            MachineAct::TakeControls,
        ),
    };
    out.keys.push(Button {
        name: name.to_string(),
        note: if near {
            note
        } else {
            "Too far to reach".to_string()
        },
        does,
        live: near,
        main: does == MachineAct::TakeControls,
    });
    out
}

const TAKE: &str = "TAKE THE CONTROLS";
