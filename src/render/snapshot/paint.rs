//! The paint on floor plates that shows (`paint.ron`), as pictures and
//! colours. Paint under a wall, a door or a window doesn't.

use super::SpriteId;
use crate::game::defs::Defs;
use crate::game::defs::RoomPart;
use crate::game::world::{quarters, ArtPiece, FloorArt};
use crate::game::world::{Heading, TileMap};
use crate::render::sprite_registry::SpriteRegistry;

type Rgb = (u8, u8, u8);

/// The paint on one tile's floor plate, under what stands there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TilePaint {
    /// The tile.
    pub x: u16,
    /// The tile.
    pub y: u16,
    /// The whole plate's picture and colour, if it is painted.
    pub floor: Option<(SpriteId, Rgb)>,
    /// The marking's picture, how it is turned and its colour.
    pub marking: Option<(SpriteId, Heading, Rgb)>,
    /// Its piece of an emblem or of some words.
    pub art: Option<ArtLook>,
}

/// One cell of a picture cut into equal cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cell {
    /// The picture.
    pub sprite: SpriteId,
    /// Which cell, across and down.
    pub at: (u8, u8),
    /// How many there are, across and down.
    pub of: (u8, u8),
}

impl Cell {
    /// All of `sprite`'s picture.
    pub fn whole(sprite: SpriteId) -> Self {
        Cell {
            sprite,
            at: (0, 0),
            of: (1, 1),
        }
    }
}

/// A piece of an emblem or of some words, as it is drawn on its plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtLook {
    /// What is on the plate's left half and on its right half, or the one
    /// picture all over it.
    pub cells: [Option<Cell>; 2],
    /// Whether the first cell covers all of the plate.
    pub whole: bool,
    /// How many quarter turns clockwise it is turned.
    pub turns: u8,
    /// Its colour.
    pub color: Rgb,
}

impl ArtLook {
    /// How `art` is drawn.
    pub fn of(defs: &Defs, art: FloorArt) -> Option<Self> {
        let sprites = SpriteRegistry::new(defs);
        let (sheet, (across, down)) = sprites.letter_sheet();
        let letter = |letter| {
            let at = SpriteRegistry::letter_cell(letter)?;
            Some(Cell {
                sprite: sheet,
                at,
                of: (across, down),
            })
        };
        let cells = match art.piece {
            ArtPiece::Emblem { id, at } => {
                let cell = Cell {
                    sprite: sprites.emblem(id)?,
                    at,
                    of: defs.paint.emblem(id)?.size,
                };
                [Some(cell), None]
            }
            ArtPiece::Small(pair) => pair.map(letter),
            ArtPiece::Large { letter: l, lower } => {
                let half = |cell: Cell| Cell {
                    at: (cell.at.0, 2 * cell.at.1 + u8::from(lower)),
                    of: (cell.of.0, 2 * cell.of.1),
                    ..cell
                };
                [letter(l).map(half), None]
            }
        };
        Some(ArtLook {
            cells,
            whole: !matches!(art.piece, ArtPiece::Small(_)),
            turns: quarters(art.turn),
            color: defs.paint.color(art.color)?.color,
        })
    }
}

/// The paint that shows on `map`, by `(x, y)`.
pub(super) fn tile_paint(defs: &Defs, map: &TileMap) -> Vec<TilePaint> {
    let sprites = SpriteRegistry::new(defs);
    let shows = |x, y| {
        let kind = map.tile(x, y);
        kind.is_some_and(|kind| defs.tile(kind).room != RoomPart::Bound)
            || map.shape(x, y).is_some()
    };
    let painted = map.painted().iter().filter(|(&(x, y), _)| shows(x, y));
    painted
        .map(|(&(x, y), paint)| {
            let color = |id| defs.paint.color(id).map(|d| d.color);
            TilePaint {
                x,
                y,
                floor: paint
                    .floor
                    .and_then(color)
                    .map(|c| (sprites.painted_plate(), c)),
                marking: paint.marking.and_then(|m| {
                    Some((sprites.paint_pattern(m.pattern)?, m.turn, color(m.color)?))
                }),
                art: paint.art.and_then(|art| ArtLook::of(defs, art)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{Marking, Paint, TileKind};

    #[test]
    fn paint_shows_round_furniture_and_not_under_walls() {
        let defs = Defs::builtin();
        let (color, pattern) = (&defs.paint.colors[4], &defs.paint.patterns[1]);
        let paint = Paint {
            floor: None,
            marking: Some(Marking {
                pattern: pattern.id,
                turn: Heading::W,
                color: color.id,
            }),
            art: None,
        };
        let mut map = TileMap::new(4, 1);
        for x in 0..3 {
            map.set_paint(x, 0, paint).unwrap();
        }
        map.set_tile(1, 0, TileKind::Table).unwrap();
        map.set_tile(2, 0, TileKind::Wall).unwrap();
        let shown = tile_paint(defs, &map);
        assert_eq!(shown.iter().map(|p| p.x).collect::<Vec<_>>(), [0, 1]);
        let id = SpriteRegistry::new(defs).paint_pattern(pattern.id).unwrap();
        assert_eq!(shown[0].marking, Some((id, Heading::W, color.color)));
        assert_eq!(shown[0].floor, None);
    }

    #[test]
    fn small_letters_are_two_to_a_plate_and_a_large_one_is_cut_across() {
        let defs = Defs::builtin();
        let color = defs.paint.colors[4].id;
        let look = |piece| {
            let turn = Heading::E;
            ArtLook::of(defs, FloorArt { piece, turn, color }).unwrap()
        };
        let small = look(ArtPiece::Small(*b"B "));
        let [Some(b), None] = small.cells else {
            panic!("one letter and a gap: {small:?}");
        };
        assert_eq!((b.at, small.whole, small.turns), ((1, 0), false, 1));
        let letter = b'B';
        let lower = look(ArtPiece::Large {
            letter,
            lower: true,
        });
        let half = lower.cells[0].unwrap();
        assert_eq!((half.at, half.of), ((1, 1), (b.of.0, 2 * b.of.1)));
    }
}
