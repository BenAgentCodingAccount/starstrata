//! The build menu for a tile: what can be built or taken down there, and
//! whether the player can afford it.

use super::*;
use crate::game::blueprint::needs_at;
use crate::game::construction::SiteAction;
use crate::game::GameEngine;

/// The build menu rows for tile `(x, y)` of the view level: "Cancel ..." for
/// a site there, otherwise what can be built there and "Deconstruct". The
/// rows' commands act on the faced tile, so the player must face `(x, y)`
/// before one is enqueued.
pub fn site_menu_at(engine: &GameEngine, x: u16, y: u16) -> Vec<SiteMenuRow> {
    let view = engine.view_grid().id;
    let z = engine.view_z();
    let site_here = engine
        .construction_sites_on(view, z)
        .into_iter()
        .find(|(sx, sy, _, _)| (*sx, *sy) == (x, y));
    if let Some((_, _, action, _)) = site_here {
        return vec![SiteMenuRow {
            label: format!("Cancel {}", site_label(engine.defs(), &action)),
            cost: String::new(),
            affordable: true,
            command: PlayerCommand::CancelSite,
        }];
    }
    let player = engine.player();
    let tile_map = &engine.view_level().tile_map;
    let defs = engine.defs();
    let here = crate::game::world::Position::new(view, x, y, z);
    crate::game::objects::site_options_at(&engine.ecs, tile_map, here)
        .into_iter()
        .map(|action| match action {
            SiteAction::Build(_) | SiteAction::BuildMaterial(_) | SiteAction::BuildObject(_) => {
                let cost = action.cost(defs);
                SiteMenuRow {
                    label: action.label(defs),
                    cost: defs.cost_string(&cost),
                    affordable: player.is_some_and(|p| {
                        crate::game::equipment::stock::affords(&engine.ecs, p, &cost)
                    }),
                    command: PlayerCommand::PlaceSite { action },
                }
            }
            SiteAction::Deconstruct => {
                let cost = crate::game::objects::deconstruct_refund_at(&engine.ecs, tile_map, here);
                SiteMenuRow {
                    label: "Deconstruct".to_string(),
                    cost: engine.wares_string(&cost),
                    affordable: true,
                    command: PlayerCommand::PlaceSite {
                        action: SiteAction::Deconstruct,
                    },
                }
            }
            SiteAction::TakeUp(kind) => {
                let refund = &defs.subfloor(kind).cost;
                SiteMenuRow {
                    label: action.label(defs),
                    cost: defs.cost_string(refund),
                    affordable: true,
                    command: PlayerCommand::PlaceSite { action },
                }
            }
            // A fixture, a repair, or laying a subfloor thing: its cost.
            other => fixture_row(engine, tile_map, (x, y), other),
        })
        .chain(
            builder_side(engine, here)
                .into_iter()
                .flat_map(|side| crate::game::fixtures::options(defs, tile_map, x, y, side))
                .map(|action| fixture_row(engine, tile_map, (x, y), action)),
        )
        .collect()
}

/// The side of the tile at `here` the player stands on, when they stand
/// right beside it on its level: the side a fixture they build there
/// hangs on.
fn builder_side(
    engine: &GameEngine,
    here: crate::game::world::Position,
) -> Option<crate::game::world::Heading> {
    let p = engine.player_position()?;
    if (p.grid, p.z) != (here.grid, here.z) {
        return None;
    }
    let dx = i8::try_from(i32::from(p.x) - i32::from(here.x)).ok()?;
    let dy = i8::try_from(i32::from(p.y) - i32::from(here.y)).ok()?;
    crate::game::world::Heading::from_offset(dx, dy)
}

/// The menu row of a fixture action on the wall at `(x, y)`: hang one (its
/// cost), or "Remove <name>" for the one there (its refund). Any other
/// action (laying a cable, a repair) shows its label and cost.
fn fixture_row(
    engine: &GameEngine,
    tile_map: &crate::game::world::TileMap,
    (x, y): (u16, u16),
    action: SiteAction,
) -> SiteMenuRow {
    let defs = engine.defs();
    let (label, cost, affordable) = match action {
        SiteAction::Unmount { side } => {
            let hung = crate::game::fixtures::on_side(x, y, side)
                .and_then(|at| Some((at, tile_map.fixture(at)?.kind)));
            match hung {
                Some((at, kind)) => (
                    format!("Remove {}", defs.fixture(kind).name.to_lowercase()),
                    engine.wares_string(&crate::game::fixtures::refund_at(defs, tile_map, at)),
                    true,
                ),
                None => (action.label(defs), String::new(), true),
            }
        }
        _ => {
            let here =
                crate::game::world::Position::new(engine.view_grid().id, x, y, engine.view_z());
            let needs = needs_at(&engine.ecs, engine.grids(), here, action);
            let cost: Vec<_> = needs.iter().map(|n| (n.pick.item(), n.count)).collect();
            (
                action.label(defs),
                defs.cost_string(&cost),
                engine
                    .player()
                    .is_some_and(|p| crate::game::equipment::stock::affords(&engine.ecs, p, &cost)),
            )
        }
    };
    SiteMenuRow {
        label,
        cost,
        affordable,
        command: PlayerCommand::PlaceSite { action },
    }
}

/// The display label for a site action ([`SiteAction::label`]).
pub(super) fn site_label(defs: &Defs, action: &SiteAction) -> String {
    action.label(defs)
}
