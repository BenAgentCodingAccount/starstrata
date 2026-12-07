//! The build menu for a tile: what can be built or taken down there, and
//! whether the player can afford it.

use super::*;
use crate::game::construction::{site_options, top_to_structure, SiteAction};
use crate::game::world::TileMap;
use crate::game::GameEngine;

/// The build menu rows for tile `(x, y)` of the view level: "Cancel ..." for
/// a site there, otherwise what can be built there and "Deconstruct". The
/// rows' commands act on the faced tile, so the player must face `(x, y)`
/// before one is enqueued.
pub fn site_menu_at(engine: &mut GameEngine, x: u16, y: u16) -> Vec<SiteMenuRow> {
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
    let player_container = engine
        .player()
        .and_then(|p| engine.ecs.get::<crate::game::world::ItemContainer>(p));
    let tile_map = &engine.view_level().tile_map;
    let defs = engine.defs();
    site_options(tile_map, x, y)
        .into_iter()
        .map(|action| match action {
            SiteAction::Build(structure) => {
                let cost = defs.structure_cost(structure);
                SiteMenuRow {
                    label: defs.structure_name(structure).to_string(),
                    cost: defs.cost_string(cost),
                    affordable: inventory_affords(player_container, cost),
                    command: PlayerCommand::PlaceSite {
                        action: SiteAction::Build(structure),
                    },
                }
            }
            SiteAction::Deconstruct => {
                let cost = deconstruct_refund(defs, tile_map, x, y);
                SiteMenuRow {
                    label: "Deconstruct".to_string(),
                    cost: defs.cost_string(cost),
                    affordable: true,
                    command: PlayerCommand::PlaceSite {
                        action: SiteAction::Deconstruct,
                    },
                }
            }
        })
        .collect()
}

/// Whether the player's inventory can afford a build cost.
fn inventory_affords(
    container: Option<&crate::game::world::ItemContainer>,
    cost: &[(u16, u16)],
) -> bool {
    let Some(container) = container else {
        return false;
    };
    cost.iter().all(|&(item_type_id, count)| {
        let owned: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == item_type_id)
            .map(|i| i.stack_count)
            .sum();
        owned >= count
    })
}

/// The refund for deconstructing the tile at `(x, y)`, without mutating the
/// map.
fn deconstruct_refund<'d>(defs: &'d Defs, tile_map: &TileMap, x: u16, y: u16) -> &'d [(u16, u16)] {
    let Some(top) = tile_map.tile(x, y) else {
        return &[];
    };
    match top {
        TileKind::Wall
        | TileKind::Door
        | TileKind::Airlock
        | TileKind::Machine
        | TileKind::Storage
        | TileKind::Cable
        | TileKind::Lamp
        | TileKind::Helm => defs.structure_cost(
            top_to_structure(top).expect("a deconstructable kind maps to a structure"),
        ),
        TileKind::Floor => defs.structure_cost(crate::game::construction::Structure::Floor),
        TileKind::Subfloor => defs.structure_cost(crate::game::construction::Structure::Subfloor),
        TileKind::Ground | TileKind::Space | TileKind::Open => &[],
    }
}

/// The display label for a site action: the structure's name, or "Deconstruct".
pub(super) fn site_label(defs: &Defs, action: &SiteAction) -> String {
    match action {
        SiteAction::Build(structure) => defs.structure_name(*structure).to_string(),
        SiteAction::Deconstruct => "Deconstruct".to_string(),
    }
}
