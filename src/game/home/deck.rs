//! The decks' drawings, one character a tile: the letters of
//! [`crate::game::demo_scene::plan`], with the cables left out, since
//! [`super::wiring`] lays them. `=` lays one where a machine stands away
//! from the walls.

use super::wiring;
use crate::game::demo_scene::plan::draw_tile;
use crate::game::world::{TileKind, TileMap, Underlay};

/// The tiles within two corners, those included.
pub(super) type Area = ((u16, u16), (u16, u16));

/// A deck: its drawing, and where its first character goes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Deck {
    pub origin: (u16, u16),
    pub drawing: &'static str,
    /// Rooms whose cables and pipes are drawn, not worked out: `(min, max)`.
    pub by_hand: &'static [Area],
    pub underlay: Underlay,
}

/// The station's decks, by level.
pub(super) const DECKS: [(i16, Deck); 3] = [
    (
        -1,
        Deck {
            origin: (78, 78),
            drawing: include_str!("decks/lower.txt"),
            by_hand: &[],
            underlay: Underlay::Space,
        },
    ),
    (
        0,
        Deck {
            origin: (53, 59),
            drawing: include_str!("decks/main.txt"),
            // The suit rooms: their pumps must not blow into every pipe.
            by_hand: &[((64, 88), (70, 92)), ((138, 92), (142, 98))],
            underlay: Underlay::Space,
        },
    ),
    (
        1,
        Deck {
            origin: (69, 79),
            drawing: include_str!("decks/upper.txt"),
            by_hand: &[],
            underlay: Underlay::Open,
        },
    ),
];

impl Deck {
    /// Every tile drawn: `(x, y, char)`, row by row.
    pub fn tiles(&self) -> impl Iterator<Item = (u16, u16, char)> {
        let (ox, oy) = self.origin;
        let rows = self.drawing.lines().zip(oy..);
        rows.flat_map(move |(row, y)| row.chars().zip(ox..).map(move |(c, x)| (x, y, c)))
    }

    /// The deck on a map of `size`, Space all round it, with its cables and
    /// pipes.
    pub fn build(&self, (w, h): (u16, u16)) -> TileMap {
        let mut map = TileMap::filled(w, h, TileKind::Space);
        map.set_underlay(self.underlay);
        for (x, y) in super::tiles(&map) {
            let _ = map.set_subfloor(x, y, false);
        }
        for (x, y, c) in self.tiles() {
            draw_tile(&mut map, (x, y), c);
        }
        wiring::lay(&mut map, self.by_hand);
        map
    }
}
