//! Applying what a mouse click on a tile decided.

use starstrata::game::world::{PlayerCommand, Position};
use starstrata::game::GameEngine;
use starstrata::render::mouse::ClickEffect;

use super::build_palette::BuildPalette;
use super::screens::{MachineScreen, MaterialScreen, TileScreen, UnderFloorScreen};
use super::state::UiState;

/// Apply `effect`, the result of a click on tile `(x, y)`.
pub(super) fn apply_click(
    effect: ClickEffect,
    engine: &mut GameEngine,
    (x, y): (u16, u16),
    ui: &mut UiState,
) {
    match effect {
        ClickEffect::None => {}
        ClickEffect::Enqueue { commands, message } => {
            for command in commands {
                engine.enqueue(command);
            }
            if let Some(text) = message {
                ui.say(text);
            }
        }
        ClickEffect::Look(screen) => ui.screens.push(screen),
        ClickEffect::Things => {
            let at = Position::new(engine.view_grid().id, x, y, engine.view_z());
            let screen = TileScreen::open(engine, at, ui.picks.ids());
            ui.screens.open(screen);
        }
        ClickEffect::UnderFloor => {
            let at = Position::new(engine.view_grid().id, x, y, engine.view_z());
            let through = ui.sees_under_floors();
            ui.screens.open(UnderFloorScreen::open(engine, at, through));
        }
        ClickEffect::MedicalOrders(id) => ui.skills.show_surgery(id),
        ClickEffect::WireRule => {
            let at = Position::new(engine.view_grid().id, x, y, engine.view_z());
            ui.screens.open(MachineScreen::open_rule(engine, at));
        }
        ClickEffect::Parts { face } => {
            let at = Position::new(engine.view_grid().id, x, y, engine.view_z());
            if let Some((dx, dy)) = face {
                engine.enqueue(PlayerCommand::Face { dx, dy });
            }
            ui.screens.open(MaterialScreen::refit(engine, at, None));
        }
        ClickEffect::Build { face } => open_build_at(engine, (x, y), face, ui),
        ClickEffect::OpenContainer(id) => ui.inventory.open_container(id),
        ClickEffect::Treat { patient, item } => engine.enqueue(PlayerCommand::Treat {
            item,
            part: ui.target,
            patient: Some(patient),
        }),
        ClickEffect::Scan(id) => {
            let scan = engine.body_by_id(id).and_then(|who| engine.scan_of(who));
            match scan {
                Some(scan) => {
                    let title = "Body readout".to_string();
                    let screen =
                        starstrata::render::mouse::LookScreen::scan(engine.defs(), &scan, title);
                    ui.screens.push(screen);
                }
                None => ui.say("Nothing to scan"),
            }
        }
    }
}

/// Open the build screen for tile `(x, y)`, turning to face it first.
fn open_build_at(
    engine: &mut GameEngine,
    (x, y): (u16, u16),
    face: Option<(i8, i8)>,
    ui: &mut UiState,
) {
    let rows: Vec<_> = starstrata::render::snapshot::site_menu_at(engine, x, y)
        .into_iter()
        .filter(|row| {
            matches!(
                row.command,
                PlayerCommand::PlaceSite { action } if action.is_build()
            )
        })
        .collect();
    if rows.is_empty() {
        ui.say("Nothing to build here");
        return;
    }
    if let Some((dx, dy)) = face {
        engine.enqueue(PlayerCommand::Face { dx, dy });
    }
    ui.screens.push(BuildPalette::beside(engine, &rows));
}
