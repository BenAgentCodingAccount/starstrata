//! What grows in the station's hydroponics room as the game starts.

use crate::game::farming::{grown, Tray};
use crate::game::world::TileKind;
use crate::game::GameEngine;

/// Each row of trays: its y, and the crop of each tray from x 64.
const ROWS: [(u16, [u16; 7]); 3] = [
    (81, [1, 1, 1, 1, 4, 4, 4]),
    (83, [2, 2, 2, 2, 6, 6, 6]),
    (85, [3, 3, 5, 5, 7, 8, 8]),
];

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
