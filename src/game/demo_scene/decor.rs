//! The decorations of the station's level 0 (`docs/design/decorations.md`):
//! screens and signs along the corridor and in the rooms, a few furnishings,
//! some mess, and emblems and words on the floor.

use crate::game::defs::{DepartmentId, EmblemId, PaintColorId, PictureId};
use crate::game::fixtures::can_hang;
use crate::game::world::{
    Art, Decoration, Fixture, FixtureAt, FixtureKind, Heading, Position, Shows,
};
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

const N: Heading = Heading::N;
const S: Heading = Heading::S;
const E: Heading = Heading::E;
const W: Heading = Heading::W;

/// What hangs where: on the wall that way of the tile.
const HUNG: [(FixtureAt, FixtureKind); 23] = [
    // Beside the doors, in the corridor.
    ((71, 89, N), sign(5)),
    ((78, 89, N), sign(6)),
    ((90, 89, N), sign(7)),
    ((103, 89, N), sign(2)),
    ((113, 89, N), sign(8)),
    ((71, 91, S), sign(4)),
    ((81, 91, S), sign(1)),
    ((95, 91, S), sign(10)),
    ((107, 91, S), sign(3)),
    ((114, 91, S), sign(9)),
    // Up and down the corridor, and where the alarm matters most.
    ((75, 89, N), STATUS),
    ((105, 89, N), STATUS),
    ((86, 91, S), STATUS),
    ((69, 101, S), STATUS),
    ((84, 101, S), STATUS),
    ((103, 87, S), STATUS),
    // Engineering and the refinery.
    ((73, 96, W), PIPES),
    ((73, 97, W), VALVE),
    ((87, 97, E), CONDUIT),
    ((99, 97, E), VENT),
    ((89, 97, W), PIPES),
    ((89, 98, W), PIPES),
    ((92, 87, S), NOTICES),
];

/// The screens, and what they show.
const SCREENS: [(FixtureAt, Shows); 20] = [
    // The corridor: the graph and the station's name, over three tiles each.
    ((82, 89, N), Shows::Machines),
    ((83, 89, N), Shows::Machines),
    ((84, 89, N), Shows::Machines),
    ((95, 89, N), Shows::Name),
    ((96, 89, N), Shows::Name),
    ((97, 89, N), Shows::Name),
    ((79, 89, N), Shows::Clock),
    // Command.
    ((65, 93, N), Shows::Alerts),
    ((66, 93, N), Shows::Alerts),
    ((67, 93, N), Shows::Clock),
    ((66, 101, S), Shows::Crew),
    ((67, 101, S), Shows::Crew),
    // Engineering.
    ((79, 93, N), Shows::Power),
    ((83, 93, N), Shows::Fuel),
    // The galley, the quarters and the medbay.
    ((74, 87, S), Shows::Picture(PictureId(3))),
    ((76, 87, S), Shows::Clock),
    ((87, 87, S), Shows::Picture(PictureId(2))),
    ((88, 87, S), Shows::Picture(PictureId(2))),
    ((101, 87, S), Shows::Department(DepartmentId(2))),
    ((112, 93, N), Shows::Department(DepartmentId(3))),
];

/// Furnishings by their kind in `decorations.ron`, and where they stand.
const FURNISHINGS: [(u16, (u16, u16)); 19] = [
    (4, (92, 89)), // a planter
    (5, (75, 91)), // benches
    (5, (99, 91)),
    (2, (71, 97)), // plants
    (2, (94, 87)),
    (3, (106, 87)),
    (15, (86, 85)), // a rug
    (13, (73, 83)), // the vending machine and the water cooler
    (14, (73, 82)),
    (12, (87, 95)), // a tool cart
    (8, (115, 95)), // cargo
    (9, (113, 93)),
    (11, (101, 95)),
    (7, (101, 96)),
    (10, (99, 95)),
    (19, (96, 96)), // mess
    (18, (92, 100)),
    (17, (70, 100)),
    (16, (87, 100)),
];

const WHITE: PaintColorId = PaintColorId(1);
const LIGHT_GREY: PaintColorId = PaintColorId(2);
const RED: PaintColorId = PaintColorId(5);
const OLIVE: PaintColorId = PaintColorId(9);

/// What is painted on the floor over several plates: its middle and colour.
const PAINTED: [((u16, u16), Art, PaintColorId); 4] = [
    ((104, 81), Art::Emblem(EmblemId(2)), RED),
    ((68, 98), Art::Emblem(EmblemId(4)), WHITE),
    (
        (108, 96),
        Art::Words {
            words: "STORES",
            large: false,
        },
        OLIVE,
    ),
    (
        (126, 90),
        Art::Words {
            words: "DOCKS",
            large: false,
        },
        LIGHT_GREY,
    ),
];

/// Put them all up.
pub(crate) fn decorate_station(engine: &mut GameEngine) {
    let hung = HUNG.into_iter().map(|(at, kind)| (at, Fixture::new(kind)));
    let screens = SCREENS.into_iter().map(|(at, shows)| {
        let screen = Fixture::new(SCREEN);
        (at, Fixture { shows, ..screen })
    });
    let defs = engine.defs().clone();
    let map = engine.tile_map_mut();
    for (at, fixture) in hung.chain(screens) {
        if map.fixture(at).is_none() && can_hang(&defs, map, fixture.kind, at) {
            let _ = map.set_fixture(at, Some(fixture));
        }
    }
    for (kind, (x, y)) in FURNISHINGS {
        let _ = engine.spawn_with_id((Position::primary(x, y), Decoration { kind }));
    }
    for ((x, y), art, color) in PAINTED {
        engine.paint_art(Position::primary(x, y), art, color, N);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::objects::footprint;
    use crate::game::world::TileKind;

    #[test]
    fn everything_hangs_has_power_and_stands_on_free_floor() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let level = engine.grids().primary().level(0).unwrap();
        for (at, kind) in HUNG {
            let hangs = level.tile_map.fixture(at).map(|f| f.kind);
            assert_eq!(hangs, Some(kind), "{at:?}");
        }
        for ((x, y, wall), shows) in SCREENS {
            let screen = engine.screen(Position::primary(x, y), wall);
            assert_eq!(screen, Some((shows, true)), "({x}, {y})");
        }
        for (kind, (x, y)) in FURNISHINGS {
            for at in footprint(engine.defs(), kind, Position::primary(x, y)) {
                let tile = level.tile_map.tile(at.x, at.y);
                assert_eq!(tile, Some(TileKind::Floor), "{kind} on {at:?}");
                assert!(!level.tile_map.is_blocked(at.x, at.y), "{kind} on {at:?}");
            }
        }
        // Nothing stands on what is painted.
        for ((x, y), art, color) in PAINTED {
            for ((dx, dy), _) in art.laid(&engine.defs().paint, N, color) {
                let at = (i32::from(x) + dx, i32::from(y) + dy);
                let at = (at.0 as u16, at.1 as u16);
                assert!(level.tile_map.paint(at.0, at.1).art.is_some(), "{at:?}");
                let tile = level.tile_map.tile(at.0, at.1);
                assert_eq!(tile, Some(TileKind::Floor), "{at:?}");
            }
        }
    }
}
