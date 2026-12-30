//! What the floors are painted (`docs/design/floor-paint.md`): a border in
//! its colour round every department, dark plates in the tunnels, stripes before every dock, and half a
//! plate in a department's colour outside its doors.

use std::collections::BTreeSet;

use super::wiring::{beside, is_tunnel, rooms};
use crate::game::defs::{Defs, PaintColorId, PaintPatternId, RoomPart};

use crate::game::world::{Heading, Marking, Paint, TileKind, TileMap, BESIDE};

type Tile = (u16, u16);

// Colours and patterns by their id in `paint.ron`.
pub(super) const WHITE: PaintColorId = PaintColorId(1);
pub(super) const LIGHT_GREY: PaintColorId = PaintColorId(2);
pub(super) const GREY: PaintColorId = PaintColorId(3);
const DARK_GREY: PaintColorId = PaintColorId(4);
pub(super) const RED: PaintColorId = PaintColorId(5);
pub(super) const ORANGE: PaintColorId = PaintColorId(6);
const AMBER: PaintColorId = PaintColorId(7);
const YELLOW: PaintColorId = PaintColorId(8);
pub(super) const OLIVE: PaintColorId = PaintColorId(9);
const GREEN: PaintColorId = PaintColorId(10);
pub(super) const TEAL: PaintColorId = PaintColorId(11);
pub(super) const BLUE: PaintColorId = PaintColorId(12);
const PURPLE: PaintColorId = PaintColorId(13);

const BORDER: PaintPatternId = PaintPatternId(1);
const CORNER: PaintPatternId = PaintPatternId(2);
const HAZARD: PaintPatternId = PaintPatternId(6);
const HALF: PaintPatternId = PaintPatternId(7);
const CHECKER: PaintPatternId = PaintPatternId(10);

/// How a room is painted: its border, and all over it.
struct Style {
    /// Any tile of it.
    at: Tile,
    border: PaintColorId,
    floor: Option<PaintColorId>,
    /// Squares over the tiles within these corners.
    checkers: &'static [(Tile, Tile)],
}

const fn style(at: Tile, border: PaintColorId) -> Style {
    Style {
        at,
        border,
        floor: None,
        checkers: &[],
    }
}

const fn filled(at: Tile, border: PaintColorId, floor: PaintColorId) -> Style {
    Style {
        floor: Some(floor),
        ..style(at, border)
    }
}

const MAIN: [Style; 20] = [
    Style {
        // The core, the arrivals hall and the corridors between.
        checkers: &[((84, 84), (96, 96)), ((117, 84), (135, 96))],
        ..style((90, 93), GREY)
    },
    style((60, 78), BLUE),        // command
    filled((60, 70), BLUE, GREY), // the captain's office
    style((81, 67), GREEN),       // hydroponics
    Style {
        checkers: &[((73, 73), (88, 88))],
        ..style((79, 76), AMBER) // the galley
    },
    style((95, 70), PURPLE), // the quarters' hall
    style((95, 67), PURPLE), // and its cabins
    style((99, 67), PURPLE),
    style((103, 66), PURPLE),
    style((107, 67), PURPLE),
    style((96, 74), PURPLE),
    style((100, 74), PURPLE),
    style((104, 74), PURPLE),
    style((108, 74), PURPLE),
    filled((104, 86), TEAL, LIGHT_GREY), // the medbay
    style((74, 94), RED),                // the armoury
    style((86, 101), ORANGE),            // engineering
    style((103, 95), ORANGE),            // the workshop
    style((106, 107), ORANGE),           // the refinery
    style((125, 108), OLIVE),            // the cargo bay
];

const LOWER: [Style; 4] = [
    style((88, 100), ORANGE),      // the reactor hall
    filled((104, 81), TEAL, GREY), // the morgue
    style((113, 81), ORANGE),      // its furnace
    style((92, 91), OLIVE),        // the old store
];

const UPPER: [Style; 3] = [
    style((86, 87), PURPLE), // the lounge
    style((74, 90), AMBER),  // the games room
    style((112, 90), BLUE),  // the observation deck
];

/// Paint level `z` of the station.
pub(super) fn paint_deck(defs: &Defs, map: &mut TileMap, z: i16) {
    let styles: &[Style] = match z {
        0 => &MAIN,
        1 => &UPPER,
        _ => &LOWER,
    };
    paint(defs, map, styles);
}

/// Paint the shuttle.
pub(super) fn paint_shuttle(defs: &Defs, map: &mut TileMap) {
    let rooms = [
        style((10, 4), BLUE),
        style((10, 10), OLIVE),
        style((10, 18), WHITE),
        style((10, 22), ORANGE),
    ];
    paint(defs, map, &rooms);
}

/// Whether `kind` bounds a room, so nothing painted under it shows.
fn is_bound(defs: &Defs, kind: Option<TileKind>) -> bool {
    kind.is_none_or(|k| defs.tile(k).room == RoomPart::Bound)
}

fn paint(defs: &Defs, map: &mut TileMap, styles: &[Style]) {
    let rooms = rooms(map);
    let of = |at: Tile| rooms.iter().find(|room| room.contains(&at));
    for style in styles {
        let room = of(style.at).unwrap_or_else(|| panic!("no room at {:?}", style.at));
        paint_room(defs, map, room, style);
        outside_doors(map, room, style.border);
    }
    for &(x, y) in rooms.iter().filter(|room| is_tunnel(room)).flatten() {
        let floor = Some(DARK_GREY);
        let was = map.paint(x, y);
        let _ = map.set_paint(x, y, Paint { floor, ..was });
    }
    let docks: Vec<Tile> = super::tiles(map)
        .filter(|&(x, y)| map.tile(x, y) == Some(TileKind::Airlock))
        .collect();
    for dock in docks {
        stripes(defs, map, dock);
    }
}

/// `room` in its style.
fn paint_room(defs: &Defs, map: &mut TileMap, room: &BTreeSet<Tile>, style: &Style) {
    for &at in room {
        let walls = BESIDE.map(|by| !room.contains(&beside(at, by)));
        let border = edge(walls).map(|(pattern, turn)| (pattern, turn, style.border));
        let is_in =
            |&(a, b): &(Tile, Tile)| (a.0..=b.0).contains(&at.0) && (a.1..=b.1).contains(&at.1);
        let checkered = style.checkers.iter().any(is_in);
        let checker = checkered.then_some((CHECKER, Heading::N, GREY));
        let was = map.paint(at.0, at.1);
        let marked = border.or(checker);
        let marking = marked.map(|(pattern, turn, color)| Marking {
            pattern,
            turn,
            color,
        });
        let paint = Paint {
            floor: style.floor.or(was.floor),
            marking: marking.or(was.marking),
            ..was
        };
        if !is_bound(defs, map.tile(at.0, at.1)) && map.takes_paint(at.0, at.1) {
            let _ = map.set_paint(at.0, at.1, paint);
        }
    }
}

/// The border of a tile with a room's edge on those sides (north, east,
/// south, west): none in the middle, or where it is between two edges.
fn edge(walls: [bool; 4]) -> Option<(PaintPatternId, Heading)> {
    use Heading::{E, N, S, W};
    Some(match walls {
        [true, false, false, false] => (BORDER, N),
        [false, true, false, false] => (BORDER, E),
        [false, false, true, false] => (BORDER, S),
        [false, false, false, true] => (BORDER, W),
        [true, false, false, true] => (CORNER, N),
        [true, true, false, false] => (CORNER, E),
        [false, true, true, false] => (CORNER, S),
        [false, false, true, true] => (CORNER, W),
        _ => return None,
    })
}

/// Half of the plate across each of `room`'s doors, in its colour, where
/// that is nobody's.
fn outside_doors(map: &mut TileMap, room: &BTreeSet<Tile>, color: PaintColorId) {
    let sides = [Heading::N, Heading::E, Heading::S, Heading::W];
    for &at in room {
        for (by, side) in BESIDE.into_iter().zip(sides) {
            let door = beside(at, by);
            let past = beside(door, by);
            let is_door = map.tile(door.0, door.1) == Some(TileKind::Door);
            let was = map.paint(past.0, past.1);
            if is_door && was.marking.is_none() && map.takes_paint(past.0, past.1) {
                let marking = Some(Marking {
                    pattern: HALF,
                    turn: side.opposite(),
                    color,
                });
                let _ = map.set_paint(past.0, past.1, Paint { marking, ..was });
            }
        }
    }
}

/// Yellow and dark stripes on the three tiles inside `dock`.
fn stripes(defs: &Defs, map: &mut TileMap, dock: Tile) {
    let sides = [Heading::N, Heading::E, Heading::S, Heading::W];
    for (by, side) in BESIDE.into_iter().zip(sides) {
        let inside = beside(dock, (-by.0, -by.1));
        let is_floor = |(x, y): Tile| {
            map.takes_paint(x, y) && !is_bound(defs, map.tile(x, y)) && map.has_subfloor(x, y)
        };
        if !is_floor(inside) {
            continue;
        }
        let row = [(0, 0), (by.1, by.0), (-by.1, -by.0)].map(|by| beside(inside, by));
        for (x, y) in row
            .into_iter()
            .filter(|&at| is_floor(at))
            .collect::<Vec<_>>()
        {
            let marking = Some(Marking {
                pattern: HAZARD,
                turn: side,
                color: YELLOW,
            });
            let floor = Some(DARK_GREY);
            let was = map.paint(x, y);
            let paint = Paint {
                floor,
                marking,
                ..was
            };
            let _ = map.set_paint(x, y, paint);
        }
    }
}
