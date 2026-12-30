//! What makes the station look lived in (`docs/design/decorations.md`):
//! what hangs on its walls, stands about and is painted on its floors.

use super::floors::{BLUE, LIGHT_GREY, OLIVE, ORANGE, RED, TEAL, WHITE};
use crate::game::defs::{DepartmentId, EmblemId, PaintColorId, PictureId};
use crate::game::fixtures::can_hang;
use crate::game::grid::GridId;
use crate::game::world::Heading::{E, N, S, W};
use crate::game::world::{Art, Decoration, Fixture, FixtureKind, Heading, Position, Shows};
use crate::game::GameEngine;

// Fixtures by their kind in `fixtures.ron`.
const SCREEN: FixtureKind = FixtureKind(2);
const STATUS: FixtureKind = FixtureKind(3);
const PIPES: FixtureKind = FixtureKind(4);
const VALVE: FixtureKind = FixtureKind(5);
const VENT: FixtureKind = FixtureKind(6);
const CONDUIT: FixtureKind = FixtureKind(7);
const NOTICES: FixtureKind = FixtureKind(8);

/// A department's sign.
const fn sign(department: u16) -> FixtureKind {
    FixtureKind(19 + department)
}

/// Where something hangs: its level, a tile, and the wall that way of it.
pub(super) type Spot = (i16, u16, u16, Heading);

pub(super) const HUNG: &[(Spot, FixtureKind)] = &[
    // Beside the doors.
    ((0, 79, 89, N), sign(6)),
    ((0, 74, 91, S), sign(8)),
    ((0, 77, 91, S), sign(10)),
    ((0, 67, 81, W), sign(4)),
    ((0, 89, 65, W), sign(5)),
    ((0, 89, 76, W), sign(6)),
    ((0, 91, 69, E), sign(7)),
    ((0, 92, 96, S), sign(1)),
    ((0, 104, 91, S), sign(10)),
    ((0, 105, 89, N), sign(2)),
    ((0, 124, 96, S), sign(3)),
    ((0, 137, 89, N), sign(9)),
    // Where the alarm matters most.
    ((0, 72, 89, N), STATUS),
    ((0, 98, 89, N), STATUS),
    ((0, 110, 89, N), STATUS),
    ((0, 91, 72, E), STATUS),
    ((0, 86, 98, N), STATUS),
    ((0, 59, 87, S), STATUS),
    ((0, 110, 80, N), STATUS),
    ((0, 120, 98, N), STATUS),
    ((1, 98, 88, E), STATUS),
    ((-1, 88, 109, S), STATUS),
    // Notices.
    ((0, 83, 91, S), NOTICES),
    ((0, 101, 70, N), NOTICES),
    ((0, 108, 98, S), NOTICES),
    // Engineering, the workshop and the refinery.
    ((0, 80, 100, W), PIPES),
    ((0, 80, 101, W), VALVE),
    ((0, 80, 107, W), PIPES),
    ((0, 94, 101, E), CONDUIT),
    ((0, 98, 105, W), PIPES),
    ((0, 98, 106, W), VALVE),
    ((0, 113, 103, E), PIPES),
    ((0, 109, 93, N), VENT),
    // The reactor hall.
    ((-1, 79, 101, W), PIPES),
    ((-1, 79, 102, W), PIPES),
    ((-1, 97, 102, E), VALVE),
    ((-1, 97, 103, E), PIPES),
    ((-1, 97, 105, E), CONDUIT),
    // The tunnels' walls, on both decks.
    ((0, 78, 94, W), PIPES),
    ((0, 78, 95, W), PIPES),
    ((0, 78, 97, E), CONDUIT),
    ((0, 78, 101, W), VALVE),
    ((0, 98, 100, S), PIPES),
    ((0, 104, 100, N), CONDUIT),
    ((0, 105, 100, N), CONDUIT),
    ((0, 109, 100, S), VALVE),
    ((0, 110, 100, S), PIPES),
    ((0, 69, 69, N), PIPES),
    ((0, 71, 69, N), PIPES),
    ((0, 116, 74, W), PIPES),
    ((0, 116, 75, W), VALVE),
    ((0, 116, 78, E), CONDUIT),
    ((-1, 105, 95, W), PIPES),
    ((-1, 105, 98, E), CONDUIT),
    ((-1, 109, 104, S), PIPES),
    ((-1, 110, 104, S), VALVE),
    ((-1, 114, 104, N), VENT),
];

/// The screens, and what they show.
pub(super) const SCREENS: &[(Spot, Shows)] = &[
    // The corridors: the graph, the station's name, the time.
    ((0, 81, 89, N), Shows::Machines),
    ((0, 82, 89, N), Shows::Machines),
    ((0, 83, 89, N), Shows::Machines),
    ((0, 101, 89, N), Shows::Name),
    ((0, 102, 89, N), Shows::Name),
    ((0, 103, 89, N), Shows::Name),
    ((0, 107, 89, N), Shows::Clock),
    // The arrivals hall and the pier.
    ((0, 120, 96, S), Shows::Clock),
    ((0, 121, 96, S), Shows::Name),
    ((0, 122, 96, S), Shows::Name),
    ((0, 123, 96, S), Shows::Name),
    ((0, 128, 96, S), Shows::Picture(PictureId(1))),
    ((0, 129, 96, S), Shows::Picture(PictureId(1))),
    ((0, 137, 91, S), Shows::Department(DepartmentId(9))),
    // Command and the captain's office.
    ((0, 59, 73, N), Shows::Alerts),
    ((0, 61, 73, N), Shows::Clock),
    ((0, 60, 87, S), Shows::Crew),
    ((0, 61, 87, S), Shows::Crew),
    ((0, 62, 71, S), Shows::Picture(PictureId(2))),
    ((0, 63, 71, S), Shows::Picture(PictureId(2))),
    // Engineering and the workshop.
    ((0, 87, 98, N), Shows::Power),
    ((0, 88, 98, N), Shows::Power),
    ((0, 91, 98, N), Shows::Fuel),
    ((0, 104, 93, N), Shows::Machines),
    ((0, 105, 93, N), Shows::Machines),
    // The galley, the quarters and the medbay.
    ((0, 83, 74, N), Shows::Clock),
    ((0, 84, 74, N), Shows::Picture(PictureId(3))),
    ((0, 98, 70, N), Shows::Picture(PictureId(2))),
    ((0, 102, 80, N), Shows::Department(DepartmentId(2))),
    ((0, 111, 87, S), Shows::Clock),
    // The cargo bay and the refinery.
    ((0, 129, 98, N), Shows::Department(DepartmentId(3))),
    ((0, 128, 98, N), Shows::Department(DepartmentId(3))),
    ((0, 104, 102, N), Shows::Power),
    // Upstairs.
    ((1, 74, 95, S), Shows::Picture(PictureId(4))),
    ((1, 75, 95, S), Shows::Picture(PictureId(4))),
    ((1, 107, 87, W), Shows::Name),
    ((1, 73, 85, N), Shows::Clock),
    // The reactor hall.
    ((-1, 85, 97, N), Shows::Fuel),
    ((-1, 90, 97, N), Shows::Power),
    ((-1, 92, 97, N), Shows::Machines),
];

/// Furnishings by their kind in `decorations.ron`, and where they stand.
pub(super) const FURNISHINGS: &[(u16, i16, (u16, u16))] = &[
    // The core: plants in its corners.
    (2, 0, (87, 85)),
    (3, 0, (92, 85)),
    (3, 0, (87, 95)),
    (2, 0, (93, 95)),
    // Benches and planters along the corridors.
    (5, 0, (82, 91)),
    (5, 0, (99, 91)),
    (4, 0, (113, 91)),
    (4, 0, (77, 89)),
    (6, 0, (89, 73)),
    (3, 0, (89, 61)),
    (13, 0, (91, 77)),
    // The arrivals hall.
    (21, 0, (125, 94)),
    (5, 0, (120, 86)),
    (5, 0, (123, 86)),
    (5, 0, (130, 86)),
    (4, 0, (125, 86)),
    (2, 0, (119, 93)),
    (3, 0, (133, 93)),
    (13, 0, (131, 95)),
    (14, 0, (120, 94)),
    // Command and the captain's office.
    (2, 0, (62, 84)),
    (3, 0, (59, 71)),
    (15, 0, (61, 71)),
    (17, 0, (64, 83)),
    // The galley.
    (13, 0, (87, 76)),
    (14, 0, (74, 76)),
    (2, 0, (78, 82)),
    // The quarters.
    (3, 0, (110, 70)),
    (2, 0, (94, 70)),
    // The medbay.
    (2, 0, (111, 80)),
    (3, 0, (98, 83)),
    // The workshop, engineering and the refinery.
    (12, 0, (102, 97)),
    (19, 0, (105, 97)),
    (12, 0, (86, 107)),
    (10, 0, (92, 100)),
    (11, 0, (93, 99)),
    (19, 0, (84, 105)),
    (18, 0, (90, 109)),
    (10, 0, (108, 110)),
    (18, 0, (111, 106)),
    // The cargo bay.
    (9, 0, (131, 100)),
    (9, 0, (131, 102)),
    (8, 0, (117, 99)),
    (7, 0, (118, 99)),
    (11, 0, (117, 107)),
    (7, 0, (133, 109)),
    (8, 0, (132, 109)),
    (16, 0, (129, 105)),
    // The tunnels.
    (16, 0, (78, 99)),
    (18, 0, (103, 100)),
    (19, 0, (116, 80)),
    (17, 0, (70, 69)),
    (18, -1, (105, 100)),
    (16, -1, (112, 104)),
    // The old store below, and a hiding place.
    (8, -1, (108, 97)),
    (20, -1, (109, 99)),
    (10, -1, (113, 99)),
    (7, -1, (91, 91)),
    (10, -1, (101, 94)),
    (7, 0, (115, 81)),
    // Upstairs.
    (2, 1, (84, 95)),
    (3, 1, (95, 84)),
    (15, 1, (86, 87)),
    (15, 1, (92, 94)),
    (2, 1, (71, 87)),
    (13, 1, (77, 87)),
    (3, 1, (108, 81)),
    (2, 1, (108, 99)),
    (15, 1, (110, 91)),
    (4, 1, (113, 97)),
    (6, 1, (115, 88)),
    (6, 1, (115, 91)),
    (4, 1, (113, 83)),
];

/// What is painted on the floors over several plates: its middle.
pub(super) const PAINTED: [((i16, u16, u16), Art, PaintColorId); 8] = [
    ((0, 91, 90), Art::Emblem(EmblemId(11)), WHITE), // the crest, in the core
    ((0, 61, 82), Art::Emblem(EmblemId(4)), BLUE),
    ((0, 104, 84), Art::Emblem(EmblemId(2)), RED),
    ((0, 125, 106), Art::Emblem(EmblemId(3)), OLIVE),
    ((0, 91, 106), Art::Emblem(EmblemId(1)), ORANGE),
    ((0, 74, 96), Art::Emblem(EmblemId(8)), RED),
    ((1, 117, 90), Art::Emblem(EmblemId(15)), LIGHT_GREY),
    ((-1, 104, 85), Art::Emblem(EmblemId(2)), TEAL),
];

/// The middle of the station's name on the arrivals hall's floor.
const NAME: (u16, u16) = (126, 88);

/// The shuttle's, in its own coordinates.
const ON_SHUTTLE: [((u16, u16, Heading), FixtureKind, Shows); 5] = [
    ((8, 8, N), SCREEN, Shows::Power),
    ((12, 8, N), SCREEN, Shows::Clock),
    ((8, 16, N), SCREEN, Shows::Picture(PictureId(3))),
    ((3, 23, W), PIPES, Shows::Name),
    ((17, 23, E), CONDUIT, Shows::Name),
];

/// Put it all up.
pub(super) fn dress(engine: &mut GameEngine, shuttle: GridId) {
    let home = GridId::PRIMARY;
    let hung = HUNG.iter().map(|&(at, kind)| (at, kind, Shows::Name));
    let screens = SCREENS.iter().map(|&(at, shows)| (at, SCREEN, shows));
    for ((z, x, y, wall), kind, shows) in hung.chain(screens) {
        hang(engine, (home, z), (x, y, wall), (kind, shows));
    }
    for (at, kind, shows) in ON_SHUTTLE {
        hang(engine, (shuttle, 0), at, (kind, shows));
    }
    for &(kind, z, (x, y)) in FURNISHINGS {
        let _ = engine.spawn_with_id((Position::new(home, x, y, z), Decoration { kind }));
    }
    for ((z, x, y), art, color) in PAINTED {
        engine.paint_art(Position::new(home, x, y, z), art, color, N);
    }
}

/// Paint the station's name on the arrivals hall's floor.
pub(super) fn paint_name(engine: &mut GameEngine) {
    let name = engine.grids().primary().name.to_uppercase();
    let words = Art::Words {
        words: &name,
        large: true,
    };
    engine.paint_art(Position::primary(NAME.0, NAME.1), words, WHITE, N);
}

/// Hang a fixture of `kind` showing `shows`, where it can hang.
fn hang(
    engine: &mut GameEngine,
    (grid, z): (GridId, i16),
    at: (u16, u16, Heading),
    (kind, shows): (FixtureKind, Shows),
) {
    let defs = engine.defs().clone();
    let level = engine
        .grids_mut()
        .get_mut(grid)
        .and_then(|g| g.level_mut(z));
    let Some(level) = level else { return };
    let map = &mut level.tile_map;
    let fits = map.fixture(at).is_none() && can_hang(&defs, map, kind, at);
    if fits {
        let fixture = Fixture {
            shows,
            ..Fixture::new(kind)
        };
        let _ = map.set_fixture(at, Some(fixture));
    }
}
