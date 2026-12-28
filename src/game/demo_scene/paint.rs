//! What the floors of the station and the shuttle start out painted
//! (`docs/design/floor-paint.md`): plain deck with a thin border round each
//! room in its colour, the same colour at its door, hazard stripes at
//! airlocks and dangerous machines, and a line down the corridor.

use crate::game::defs::{PaintColorId, PaintPatternId};
use crate::game::world::{Heading, Marking, Paint, TileMap};

// Colours and patterns by their id in `paint.ron`.
const WHITE: PaintColorId = PaintColorId(1);
const LIGHT_GREY: PaintColorId = PaintColorId(2);
const GREY: PaintColorId = PaintColorId(3);
const DARK_GREY: PaintColorId = PaintColorId(4);
const RED: PaintColorId = PaintColorId(5);
const ORANGE: PaintColorId = PaintColorId(6);
const AMBER: PaintColorId = PaintColorId(7);
const YELLOW: PaintColorId = PaintColorId(8);
const OLIVE: PaintColorId = PaintColorId(9);
const GREEN: PaintColorId = PaintColorId(10);
const TEAL: PaintColorId = PaintColorId(11);
const BLUE: PaintColorId = PaintColorId(12);
const PURPLE: PaintColorId = PaintColorId(13);

const BORDER: PaintPatternId = PaintPatternId(1);
const CORNER: PaintPatternId = PaintPatternId(2);
const LINE: PaintPatternId = PaintPatternId(4);
const HAZARD: PaintPatternId = PaintPatternId(6);
const HALF: PaintPatternId = PaintPatternId(7);
const CHECKER: PaintPatternId = PaintPatternId(10);
const BOX: PaintPatternId = PaintPatternId(11);

/// A rectangle of tiles, corners included: top left, bottom right.
type Area = ((u16, u16), (u16, u16));

/// Each room of level 0, inside its walls, and its colour.
const ROOMS: [(Area, PaintColorId); 9] = [
    (((63, 79), (71, 87)), GREEN),    // hydroponics
    (GALLEY, AMBER),                  // galley
    (((83, 79), (95, 87)), PURPLE),   // crew quarters
    (MEDBAY, TEAL),                   // medbay
    (((109, 79), (115, 87)), RED),    // armoury
    (((63, 93), (71, 101)), BLUE),    // command
    (((73, 93), (87, 101)), ORANGE),  // engineering
    (((89, 93), (99, 101)), ORANGE),  // refinery
    (((101, 93), (115, 101)), OLIVE), // storage
];
const GALLEY: Area = ((73, 79), (81, 87));
const MEDBAY: Area = ((97, 79), (107, 87));

/// The corridor's tiles before each doorway, the way the room lies, and its
/// colour.
const DOORWAYS: [((u16, u16), Heading, PaintColorId); 10] = [
    ((70, 89), Heading::N, GREEN),
    ((77, 89), Heading::N, AMBER),
    ((89, 89), Heading::N, PURPLE),
    ((102, 89), Heading::N, TEAL),
    ((112, 89), Heading::N, RED),
    ((70, 91), Heading::S, BLUE),
    ((80, 91), Heading::S, ORANGE),
    ((94, 91), Heading::S, ORANGE),
    ((105, 91), Heading::S, OLIVE),
    ((106, 91), Heading::S, OLIVE),
];

/// Paint the station's level 0.
pub(super) fn paint_station(map: &mut TileMap) {
    fill(map, MEDBAY, LIGHT_GREY);
    mark(map, GALLEY, CHECKER, Heading::N, GREY);
    for (room, color) in ROOMS {
        border(map, room, color);
    }
    for (at, toward, color) in DOORWAYS {
        mark(map, (at, at), HALF, toward, color);
    }
    mark(map, ((69, 90), (140, 90)), LINE, Heading::E, GREY);
    // The airlocks, the refinery and engineering's reactor.
    hazard(map, ((63, 89), (63, 91)), Heading::W);
    hazard(map, ((91, 95), (97, 95)), Heading::N);
    hazard(map, ((91, 98), (97, 98)), Heading::S);
    hazard(map, ((80, 99), (81, 99)), Heading::N);
    paint_pier(map);
    // Where storage's piles go.
    mark(map, ((103, 99), (108, 99)), BOX, Heading::N, OLIVE);
}

/// Paint the docking bridge: stripes inside each dock, and its suit room.
fn paint_pier(map: &mut TileMap) {
    hazard(map, ((141, 89), (141, 91)), Heading::E);
    hazard(map, ((129, 89), (131, 89)), Heading::N);
    hazard(map, ((134, 91), (136, 91)), Heading::S);
    border(map, ((120, 93), (122, 97)), WHITE);
    hazard(map, ((120, 94), (120, 94)), Heading::W);
    mark(map, ((121, 91), (121, 91)), HALF, Heading::S, WHITE);
}

/// Paint the reactor hall.
pub(crate) fn paint_lower_deck(map: &mut TileMap) {
    border(map, ((73, 94), (99, 101)), ORANGE);
}

/// Paint the morgue: grey, stripes before the chute and the furnace.
pub(crate) fn paint_morgue(map: &mut TileMap) {
    fill(map, ((97, 79), (106, 87)), GREY);
    border(map, ((97, 79), (106, 87)), TEAL);
    border(map, ((108, 79), (111, 83)), ORANGE);
    hazard(map, ((97, 83), (97, 83)), Heading::W);
    hazard(map, ((109, 80), (109, 80)), Heading::N);
}

/// Paint the lounge.
pub(crate) fn paint_upper_deck(map: &mut TileMap) {
    border(map, ((73, 79), (95, 87)), PURPLE);
}

/// Paint the shuttle, in its own coordinates.
pub(super) fn paint_shuttle(map: &mut TileMap) {
    border(map, ((3, 3), (11, 5)), BLUE);
    border(map, ((6, 7), (11, 11)), WHITE);
    border(map, ((3, 13), (11, 16)), ORANGE);
    // Where the mining modules' ore comes out, and the airlock.
    hazard(map, ((3, 3), (3, 3)), Heading::N);
    hazard(map, ((11, 3), (11, 3)), Heading::N);
    hazard(map, ((3, 7), (3, 9)), Heading::W);
}

/// Change the paint of every tile of `area` that has a floor plate.
fn repaint(map: &mut TileMap, area: Area, change: impl Fn(&mut Paint)) {
    let ((x0, y0), (x1, y1)) = area;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let mut paint = map.paint(x, y);
            change(&mut paint);
            let _ = map.set_paint(x, y, paint);
        }
    }
}

/// The whole of `area`'s plates in `color`.
fn fill(map: &mut TileMap, area: Area, color: PaintColorId) {
    repaint(map, area, |paint| paint.floor = Some(color));
}

/// `pattern` on every tile of `area`, turned `turn`.
fn mark(
    map: &mut TileMap,
    area: Area,
    pattern: PaintPatternId,
    turn: Heading,
    color: PaintColorId,
) {
    let marking = Marking {
        pattern,
        turn,
        color,
    };
    repaint(map, area, |paint| paint.marking = Some(marking));
}

/// Yellow and dark stripes along the `edge` side of `area`'s tiles.
fn hazard(map: &mut TileMap, area: Area, edge: Heading) {
    fill(map, area, DARK_GREY);
    mark(map, area, HAZARD, edge, YELLOW);
}

/// A border round the inside of `area`.
fn border(map: &mut TileMap, area: Area, color: PaintColorId) {
    let ((x0, y0), (x1, y1)) = area;
    for (side, edge) in [
        (((x0, y0), (x1, y0)), Heading::N),
        (((x1, y0), (x1, y1)), Heading::E),
        (((x0, y1), (x1, y1)), Heading::S),
        (((x0, y0), (x0, y1)), Heading::W),
    ] {
        mark(map, side, BORDER, edge, color);
    }
    for (corner, turn) in [
        ((x0, y0), Heading::N),
        ((x1, y0), Heading::E),
        ((x1, y1), Heading::S),
        ((x0, y1), Heading::W),
    ] {
        mark(map, (corner, corner), CORNER, turn, color);
    }
}
