//! What the station has at the start and where it keeps it: its shelves,
//! its crops and what its stove cooks.

use crate::game::defs::StockpileFilter::{self, All, Food, Fuel, Materials, Medical, Weapons};
use crate::game::farming::{grown, Tray};
use crate::game::grid::GridId;
use crate::game::storage::put_in;
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

type Tile = (u16, u16);

/// A stockpile: its level, its corners, what it keeps, and what is on its
/// first tile (in the unit there, or lying on it) as (item kind, count).
struct Shelf(i16, Tile, Tile, StockpileFilter, &'static [(u16, u16)]);

const RATION: (u16, u16) = (2, 10);
const FIRST_AID_KIT: (u16, u16) = (54, 1);
const EXTINGUISHER: (u16, u16) = (135, 1);
/// A suit, a helmet, a tank and a mask.
const EVA_GEAR: [(u16, u16); 4] = [(27, 1), (28, 1), (22, 1), (12, 1)];

const SHELVES: &[Shelf] = &[
    // The cargo bay: its north rack, its south rack, and piles on its floor.
    Shelf(0, (118, 101), (119, 101), Fuel, &[(95, 13)]),
    Shelf(0, (120, 101), (120, 101), Food, &[RATION, RATION]),
    Shelf(0, (121, 101), (121, 101), Food, &[RATION, RATION]),
    Shelf(0, (122, 101), (122, 101), Food, &[]),
    Shelf(0, (125, 101), (125, 101), Fuel, &[(3, 3)]),
    Shelf(0, (126, 101), (126, 101), Materials, &[(4, 20), (4, 20)]),
    Shelf(0, (127, 101), (127, 101), Materials, &[(5, 20), (148, 20)]),
    Shelf(0, (128, 101), (129, 101), Materials, &[(6, 5), (6, 5)]),
    Shelf(0, (118, 103), (118, 103), All, &EVA_GEAR),
    Shelf(0, (119, 103), (122, 103), All, &[]),
    Shelf(
        0,
        (125, 103),
        (126, 103),
        Medical,
        &[
            (29, 5),
            (30, 5),
            (31, 5),
            (32, 5),
            (33, 5),
            (34, 1),
            (34, 1),
            (35, 1),
            (42, 1),
            (43, 1),
            (47, 1),
            (48, 1),
            FIRST_AID_KIT,
            (59, 1),
        ],
    ),
    Shelf(0, (127, 103), (129, 103), Materials, &[]),
    Shelf(0, (120, 107), (121, 108), Materials, &[(4, 20)]),
    Shelf(0, (122, 107), (123, 108), Materials, &[(5, 10)]),
    Shelf(0, (124, 107), (130, 108), Materials, &[(6, 3)]),
    // The refinery's ore, and what is made of it.
    Shelf(0, (101, 107), (108, 108), Materials, &[]),
    // The workshop's table and units.
    Shelf(0, (105, 95), (105, 95), All, &[(1, 1)]),
    Shelf(0, (106, 95), (106, 95), All, &[(24, 1)]),
    Shelf(0, (98, 96), (98, 96), All, &[(82, 1), EXTINGUISHER]),
    Shelf(0, (98, 97), (98, 97), All, &[(83, 1), FIRST_AID_KIT]),
    // The armoury's units: guns and armour, magazines and cells, loose
    // rounds; then its tables.
    Shelf(
        0,
        (69, 93),
        (69, 93),
        Weapons,
        &[
            (85, 1),
            (85, 1),
            (106, 1),
            (106, 1),
            (108, 1),
            (108, 1),
            (109, 1),
            (109, 1),
            (8, 1),
            (8, 1),
            (84, 1),
            (84, 1),
            EXTINGUISHER,
        ],
    ),
    Shelf(
        0,
        (70, 93),
        (70, 93),
        Weapons,
        &[
            (88, 1),
            (88, 1),
            (88, 1),
            (88, 1),
            (88, 1),
            (88, 1),
            (112, 1),
            (112, 1),
            (112, 1),
            (112, 1),
            (112, 1),
            (112, 1),
            (113, 1),
            (113, 1),
            (113, 1),
            (113, 1),
            (113, 1),
            (113, 1),
            (89, 1),
            (89, 1),
            (89, 1),
            (89, 1),
            (89, 1),
            (89, 1),
        ],
    ),
    Shelf(
        0,
        (71, 93),
        (71, 93),
        Weapons,
        &[
            (90, 30),
            (90, 30),
            (90, 30),
            (90, 30),
            (114, 30),
            (114, 30),
            (114, 30),
            (114, 30),
            (115, 20),
            (115, 20),
            (115, 20),
            (115, 20),
            (92, 1),
            (92, 1),
            (91, 20),
        ],
    ),
    Shelf(0, (70, 96), (70, 96), Weapons, &[(106, 1)]),
    Shelf(0, (71, 96), (71, 96), Weapons, &[(107, 1)]),
    Shelf(0, (72, 96), (72, 96), Weapons, &[(108, 1)]),
    Shelf(0, (70, 98), (70, 98), Weapons, &[(109, 1)]),
    Shelf(0, (71, 98), (71, 98), Weapons, &[(85, 1)]),
    Shelf(0, (72, 98), (72, 98), Weapons, &[(86, 1)]),
    Shelf(0, (71, 99), (71, 99), Weapons, &[(111, 1)]),
    Shelf(0, (72, 99), (72, 99), Weapons, &[(87, 1)]),
    // The captain's desk and cabinet.
    Shelf(0, (61, 69), (61, 69), Weapons, &[(110, 1)]),
    Shelf(0, (61, 67), (61, 67), All, &[FIRST_AID_KIT, EXTINGUISHER]),
    Shelf(0, (56, 84), (56, 84), All, &[FIRST_AID_KIT, EXTINGUISHER]),
    // The medbay: kits, bottles and syringes, blood, and its table.
    Shelf(
        0,
        (107, 87),
        (107, 87),
        Medical,
        &[
            (54, 1),
            (54, 1),
            (55, 1),
            (55, 1),
            (56, 1),
            (56, 1),
            (57, 1),
            (57, 1),
            (58, 1),
            (58, 1),
            (59, 1),
            (59, 1),
            (60, 1),
            (60, 1),
        ],
    ),
    Shelf(
        0,
        (108, 87),
        (108, 87),
        Medical,
        &[
            (35, 1),
            (36, 1),
            (37, 1),
            (38, 1),
            (39, 1),
            (40, 1),
            (41, 1),
            (42, 1),
            (43, 1),
            (44, 1),
            (45, 1),
            (46, 1),
            (34, 1),
            (34, 1),
            (34, 1),
        ],
    ),
    Shelf(
        0,
        (109, 87),
        (109, 87),
        Medical,
        &[
            (62, 1),
            (63, 1),
            (64, 1),
            (65, 1),
            (66, 1),
            (67, 1),
            (68, 1),
            (69, 1),
            (62, 1),
            (62, 1),
            (75, 1),
        ],
    ),
    Shelf(0, (110, 87), (110, 87), Medical, &[]),
    Shelf(0, (106, 85), (106, 85), Medical, &[FIRST_AID_KIT]),
    Shelf(0, (107, 85), (107, 85), Medical, &[(61, 1)]),
    Shelf(0, (108, 85), (108, 85), Medical, &[(53, 5)]),
    // The galley: its units and its tables.
    Shelf(
        0,
        (75, 74),
        (75, 74),
        Medical,
        &[FIRST_AID_KIT, EXTINGUISHER],
    ),
    Shelf(0, (76, 74), (76, 74), Food, &[RATION, EXTINGUISHER]),
    Shelf(0, (77, 74), (78, 74), Food, &[]),
    Shelf(0, (76, 77), (77, 78), Food, &[(2, 1)]),
    Shelf(0, (80, 77), (81, 78), Food, &[(2, 1)]),
    Shelf(0, (83, 78), (84, 79), Food, &[]),
    // The suit rooms' lockers.
    Shelf(0, (66, 89), (66, 89), All, &EVA_GEAR),
    Shelf(0, (67, 89), (67, 89), All, &EVA_GEAR),
    Shelf(0, (68, 89), (68, 89), All, &[]),
    Shelf(0, (139, 95), (139, 95), All, &EVA_GEAR),
    Shelf(0, (139, 96), (139, 96), All, &EVA_GEAR),
    Shelf(0, (139, 97), (139, 97), All, &[]),
    // The reactor hall's units.
    Shelf(
        -1,
        (86, 97),
        (86, 97),
        Medical,
        &[FIRST_AID_KIT, EXTINGUISHER],
    ),
    Shelf(-1, (87, 97), (89, 97), Fuel, &[(95, 6)]),
    // What somebody left in the old store, off the tunnels.
    Shelf(-1, (110, 95), (110, 95), All, &[(6, 2), (3, 1)]),
    Shelf(-1, (112, 95), (112, 95), All, &[(5, 8), (2, 3)]),
    // The lounge's tables, and those under the glass.
    Shelf(1, (86, 84), (87, 84), Food, &[]),
    Shelf(1, (93, 96), (94, 96), Food, &[]),
    Shelf(1, (71, 93), (72, 93), Food, &[]),
    Shelf(1, (108, 88), (109, 88), Food, &[]),
    Shelf(1, (108, 92), (109, 92), Food, &[]),
];

/// The shuttle's, in its own coordinates: ammunition and fuel, medicine,
/// and two suits. Nothing aboard keeps ore: crew unload it.
const ABOARD: &[Shelf] = &[
    Shelf(
        0,
        (6, 6),
        (6, 6),
        Weapons,
        &[
            (112, 1),
            (112, 1),
            (112, 1),
            (115, 20),
            (115, 20),
            (114, 30),
        ],
    ),
    Shelf(
        0,
        (14, 18),
        (14, 18),
        Medical,
        &[FIRST_AID_KIT, EXTINGUISHER],
    ),
    Shelf(0, (13, 21), (13, 21), Fuel, &[(95, 4)]),
    Shelf(0, (14, 21), (14, 21), All, &EVA_GEAR),
    Shelf(0, (7, 18), (8, 18), Weapons, &[]),
];

/// The guns on the shuttle's table: `(x, y, item kind, count)`.
pub(super) const LYING_ON_SHUTTLE: [(u16, u16, u16, u16); 2] = [(7, 18, 106, 1), (8, 18, 108, 1)];

/// Mark every stockpile of the station and the `shuttle`, and put what
/// they start with on them.
pub(super) fn fill(engine: &mut GameEngine, shuttle: GridId) {
    let ours = SHELVES.iter().map(|s| (GridId::PRIMARY, s));
    let aboard = ABOARD.iter().map(|s| (shuttle, s));
    for (grid, &Shelf(z, from, to, keeps, holds)) in ours.chain(aboard) {
        engine.mark_zones(grid, z, &[(from, to, keeps)]);
        for &(kind, count) in holds {
            put_in(
                &mut engine.ecs,
                Position::new(grid, from.0, from.1, z),
                kind,
                count,
            );
        }
    }
}

/// The crops of each row of the dome's trays, by its y.
const ROWS: [(u16, &[u16]); 5] = [
    (62, &[1, 1, 1, 1]),
    (64, &[2, 2, 2, 2, 6, 6, 6]),
    (66, &[1, 1, 3, 3, 5, 5, 4, 4]),
    (68, &[7, 8, 8, 4, 4, 1, 1]),
    (70, &[2, 2, 3, 3]),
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
pub(super) fn plan_meals(engine: &mut GameEngine) {
    let at = Position::primary(86, 74);
    debug_assert_eq!(engine.players_maker(at), Some(TileKind::Stove));
    for (recipe, count) in MENU {
        engine.keep_fabricated(at, recipe, count);
    }
}

/// Fill the dome's trays, each plant a different way along so they don't
/// all want picking at once.
pub(super) fn plant_crops(engine: &mut GameEngine) {
    let def = engine.defs().crops.clone();
    let level = engine.base_level_mut();
    let mut n = 0;
    for (y, crops) in ROWS {
        let trays = (0..level.tile_map.width())
            .filter(|&x| level.tile_map.tile(x, y) == Some(TileKind::Hydroponics));
        for (x, &crop) in trays.collect::<Vec<_>>().into_iter().zip(crops) {
            let mut plant = grown(&def, crop, 80 + n * 380 % 800);
            if let Some(plant) = &mut plant {
                plant.untended = n * 170 % def.tray.tend_from_s;
            }
            let tray = Tray {
                sow: Some(crop),
                plant,
                water: def.tray.holds_ml,
                done: 0,
            };
            level.trays.insert((x, y), tray);
            n += 1;
        }
    }
}
