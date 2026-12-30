//! The demo station's base level (level 0): its floor plan and the reactor
//! in engineering. The decks above and below are in
//! [`crate::game::demo_levels`].

use super::plan::Plan;
use crate::game::world::{Heading, TileKind, TileMap, Underlay};

/// Station bounds (its hull, corners inclusive), for camera fitting and
/// filling it with air.
pub const STATION_MIN_X: u16 = 62;
/// Station bounds: the end of the docking bridge ([`super::pier`]).
pub const STATION_MAX_X: u16 = 142;
/// Station bounds.
pub const STATION_MIN_Y: u16 = 78;
/// Station bounds.
pub const STATION_MAX_Y: u16 = 102;

/// Engineering's reactor (an entity), on level 0. The reactor hall below
/// (level −1, [`crate::game::demo_levels::HALL_REACTORS`]) feeds the same
/// network through the cable riser at (86, 100).
pub const STATION_REACTOR: (u16, u16) = (80, 98);

/// The galley's stove, on level 0.
pub const STATION_STOVE: (u16, u16) = (80, 80);

/// The first of engineering's two fabricators, on level 0.
pub const STATION_FABRICATOR: (u16, u16) = (76, 97);

/// The sensors the station starts with, one of each kind, outside command's
/// south wall and facing away from it.
pub const STATION_SENSORS: [(TileKind, (u16, u16)); 3] = [
    (TileKind::Telescope, (64, 103)),
    (TileKind::PassiveRadar, (67, 103)),
    (TileKind::ActiveRadar, (70, 103)),
];

/// The station's level 0 (the plan legend is in [`super::plan`]).
///
/// A corridor runs east and west (y 89..=91) to the door at (116, 90), and
/// on through it as the docking bridge ([`super::pier::PIER_PLAN`]), with five rooms north of it and four south. At its west end a door leads
/// into the suit room (x 63..=67, three lockers), whose airlock at (62, 90)
/// opens to space: the way out for a spacewalk, emptied and filled by itself
/// ([`super::airlock`]). The rooms:
///
/// - **North, west to east:** hydroponics (x 63..=71), galley (73..=81, the stove at (80, 80)), crew
///   quarters (83..=95: bunks at the crew's homes, a locker each, a mess
///   table, the stairs up at (84, 85), the riser to the lounge), medbay (97..=107,
///   behind its door: two medical beds with an IV stand between them, a
///   sleeper, a body scanner, an oxygen generator to fill tanks, an operating table, stocked storage units),
///   armoury (109..=115, behind its door: tables of guns, units of
///   ammunition, a recharger).
/// - **South, west to east:** command (63..=71, behind its door: two sensor
///   consoles, the sensors outside its south wall), engineering (73..=87,
///   behind its door: machines, two fabricators, a reactor, batteries, the
///   riser and the ladder at (74, 100) down to the reactor hall), the refinery (89..=99,
///   behind its door, two refineries, six air intakes round them to take in their fumes, lockers on
///   its south wall), storage (101..=115: two racks of storage units, a recharger).
///
/// Every room has a cable run round its walls, fed from the corridor's two
/// cable runs through its doorway or a wall beside its door. Wall lights hang over the runs, so the whole
/// level is lit to at least level 7 and every light is powered (`tests/`).
/// The air pipes follow the same runs: an air supply in engineering, one in
/// the reactor hall below, and a tank of good air feed the vents of every room
/// on all three decks, and take back what the intakes bring.
/// Windows look out of the hull. What its floors are painted is in [`super::paint`].
pub const STATION_PLAN: Plan = Plan {
    origin: (STATION_MIN_X, STATION_MIN_Y),
    rows: &[
        "###ooooo#####ooooo######o#o#o#o#######ooooo############",
        "#=^=====^=#=SSSSS=^=#=^k=k=k=k=k^=#==^=====^==#=^SSS^=#",
        "#=.......=#=......e=#=...........=#=..Z...Q..=#=.....=#",
        "#=ppppppp=#=..TTT..=#=.b.b.b.b.b.=#=.........=#=.TTT.=#",
        "#=.......=#=..TTT..=#=...........=#=.BiB....S=#=.TTT.=#",
        "#=ppppppp=#=.......=#=....TTT...b=#=........S=#=.....=#",
        "#=.......=#=..TTT..=#=....TTT....=#=h.....X.S=#=.TTT.=#",
        "#=ppppppp=#=..TTT..=#=s.........R=#=R.TTT...S=#=C....=#",
        "#=V.....G=#=V.....G=#=.V.......G.=#=V.......g=#=V...G=#",
        "#==v===v==#==v===v==#==v=======v==#==v=====v==#=v===v=#",
        "########=######=###########=############+#%#######+%###",
        "#^kkk=%====^=======^====^======^=====^=======^========#",
        "A=...=+..........V.................V..................#",
        "#=vG==%====v=========v====v========v====v=======v=====#",
        "#######%+####%####+##########%##+##########==##########",
        "#=^===^===#=^=L=^===^=O=^=#==^=====^==#==^==========^=#",
        "#=V.....G=#=.............=#=G........=#=.............=#",
        "#=..TTT..=#=..M...M...M..=#=..V...V..=#=.SSSSS.SSSSS.=#",
        "#=..TTT..=#===============#===========#=.............=#",
        "#=.......=#=..F.......FPP=#=.VNVNV.V.=#=.SSSSS.SSSSS.=#",
        "#=.......=#=............P=#=t........=#=.............=#",
        "#=......T=#=............P=#=W........=#=.............=#",
        "#=.U.U.M.=#=hV.........GR=#=.........=#=V..........GC=#",
        "#=v=====v=#==v===v=v===v==#=KK=v=v=KK=#==v====v====v==#",
        "###############ooooooo########ooooo######ooooooooooo###",
    ],
};

/// Build the demo station's level 0 into `tile_map`: Space everywhere
/// outside the hull (the map-wide underlay is Space too), then the plan.
pub fn build_demo_station(tile_map: &mut TileMap) {
    tile_map.set_underlay(Underlay::Space);
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            let _ = tile_map.set_tile(x, y, TileKind::Space);
            let _ = tile_map.set_subfloor(x, y, false);
        }
    }
    STATION_PLAN.draw(tile_map);
    super::pier::PIER_PLAN.draw(tile_map);
    super::pier::EVA_PLAN.draw(tile_map);
    super::plan::lay_air_pipes(tile_map);
    super::plan::lay_water_pipes(tile_map);
    super::airlock::SUIT_ROOM.build(tile_map);
    super::airlock::EVA_ROOM.build(tile_map);
    mount(tile_map, &STATION_SENSORS, Heading::S);
    super::paint::paint_station(tile_map);
}

/// Hang each of `modules` on the outside of a hull, facing `facing`.
pub(super) fn mount(map: &mut TileMap, modules: &[(TileKind, (u16, u16))], facing: Heading) {
    for &(kind, (x, y)) in modules {
        let _ = map.set_tile(x, y, kind);
        let _ = map.set_heading(x, y, facing);
    }
}
