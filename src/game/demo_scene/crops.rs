//! What grows in the station's hydroponics room as the game starts, and what
//! the galley's stove keeps ready from it.

use super::STATION_STOVE;
use crate::game::farming::{grown, Tray};
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// Each row of trays: its y, and the crop of each tray from x 64.
const ROWS: [(u16, [u16; 7]); 3] = [
    (81, [1, 1, 1, 1, 4, 4, 4]),
    (83, [2, 2, 2, 2, 6, 6, 6]),
    (85, [3, 3, 5, 5, 7, 8, 8]),
];

/// The recipes of `fabricator.ron` the stove keeps so many of.
const MENU: [(u16, u16); 7] = [
    (100, 4), // Bread
    (101, 4), // Baked Potato
    (110, 3), // Vegetable Soup
    (111, 3), // Tofu Stir-Fry
    (112, 2), // Chilli Stew
    (113, 2), // Pizza
    (114, 4), // Strawberry Cake
];

/// Tell the galley's stove what to keep ready.
pub fn plan_meals(engine: &mut GameEngine) {
    let at = Position::primary(STATION_STOVE.0, STATION_STOVE.1);
    debug_assert_eq!(engine.players_maker(at), Some(TileKind::Stove));
    for (recipe, count) in MENU {
        engine.keep_fabricated(at, recipe, count);
    }
}

/// Fill the station's trays, each plant a different way along so they don't
/// all want picking at once.
pub fn plant_crops(engine: &mut GameEngine) {
    let def = engine.defs().crops.clone();
    let level = engine.base_level_mut();
    for (row, (y, crops)) in (0u32..).zip(ROWS) {
        for (i, (x, crop)) in (0u32..).zip((64..).zip(crops)) {
            debug_assert_eq!(level.tile_map.tile(x, y), Some(TileKind::Hydroponics));
            let part = 80 + (row * 7 + i) * 380 % 800;
            let mut plant = grown(&def, crop, part);
            if let Some(plant) = &mut plant {
                plant.untended = (row * 7 + i) * 170 % def.tray.tend_from_s;
            }
            let tray = Tray {
                sow: Some(crop),
                plant,
                water: def.tray.holds_ml,
                done: 0,
            };
            level.trays.insert((x, y), tray);
        }
    }
}
