//! The demo station's levels above and below its base level
//! (`docs/design/z-levels.md`, phases 2 and 3).
//!
//! The station spans levels −1 to +1, all the size of the demo map:
//!
//! - **Level −1, the lower deck:** one sealed room under engineering. Its
//!   underlay is Space (the station hangs in space).
//! - **Level 0:** the station from [`crate::game::demo_scene`].
//! - **Level +1, the upper deck:** one sealed room over the crew quarters,
//!   with a 3×2 hole ([`UPPER_DECK_HOLE`]) down to the quarters and a
//!   one-tile stairwell ([`STAIRWELL`]). Its underlay is Open. On level 0
//!   and +1, taking up a floor and subfloor leaves a hole, Open
//!   ([`crate::game::construction::bare_tile`]); over Space below it is
//!   drawn as Space ([`crate::game::sight::shown_as`]).
//!
//! Outside the decks every level is Space. The ways between them: stairs on
//! level 0 at [`STAIRWELL`] climbing north to the upper deck, and a ladder
//! at [`LADDER`] on levels 0 and −1.

use crate::game::heading::Heading;
use crate::game::level::{Level, Levels};
use crate::game::world::{TileKind, TileMap, Underlay};

/// A rectangle of tiles, corners inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Top-left corner.
    pub min: (u16, u16),
    /// Bottom-right corner.
    pub max: (u16, u16),
}

impl Rect {
    /// Whether `(x, y)` is inside or on the edge.
    pub fn contains(&self, x: u16, y: u16) -> bool {
        (self.min.0..=self.max.0).contains(&x) && (self.min.1..=self.max.1).contains(&y)
    }
}

/// The lower deck's walls (level −1), under engineering.
pub const LOWER_DECK: Rect = Rect {
    min: (92, 74),
    max: (114, 86),
};

/// The upper deck's walls (level +1), over the crew quarters.
pub const UPPER_DECK: Rect = Rect {
    min: (66, 74),
    max: (88, 86),
};

/// The hole in the upper deck's floor, over the crew quarters.
pub const UPPER_DECK_HOLE: Rect = Rect {
    min: (76, 79),
    max: (78, 80),
};

/// The upper deck's stairwell: Open on level +1, over the stairs up on
/// level 0. Their uphill heading is north, so they land on the upper deck's
/// floor at `(70, 83)`.
pub const STAIRWELL: (u16, u16) = (70, 84);

/// Where the ladder between the lower deck and engineering stands, on
/// levels −1 and 0.
pub const LADDER: (u16, u16) = (112, 84);

/// The demo station's levels: `base` (level 0) with the lower deck below it
/// and the upper deck above it, and the stairs and ladder between them.
pub fn demo_station_levels(mut base: TileMap) -> Levels {
    let (w, h) = (base.width(), base.height());
    let (sx, sy) = STAIRWELL;
    let _ = base.set_tile(sx, sy, TileKind::Stairs);
    let _ = base.set_heading(sx, sy, Heading::N);
    let _ = base.set_tile(LADDER.0, LADDER.1, TileKind::Ladder);
    let mut lower = lower_deck(w, h);
    let _ = lower.set_tile(LADDER.0, LADDER.1, TileKind::Ladder);
    let upper = upper_deck(w, h);
    Levels::from_levels(
        -1,
        vec![Level::new(lower), Level::new(base), Level::new(upper)],
    )
    .expect("every demo level has the demo map's size")
}

/// Level −1: Space with the lower deck in it.
fn lower_deck(w: u16, h: u16) -> TileMap {
    let mut map = TileMap::filled(w, h, TileKind::Space);
    map.set_underlay(Underlay::Space);
    room(&mut map, LOWER_DECK);
    // A storage rack along the north wall.
    for x in 96..=100 {
        let _ = map.set_tile(x, LOWER_DECK.min.1 + 1, TileKind::Storage);
    }
    map
}

/// Level +1: Space with the upper deck in it, its hole and stairwell open.
fn upper_deck(w: u16, h: u16) -> TileMap {
    let mut map = TileMap::filled(w, h, TileKind::Space);
    map.set_underlay(Underlay::Open);
    room(&mut map, UPPER_DECK);
    let hole = UPPER_DECK_HOLE;
    for y in hole.min.1..=hole.max.1 {
        for x in hole.min.0..=hole.max.0 {
            open(&mut map, x, y);
        }
    }
    open(&mut map, STAIRWELL.0, STAIRWELL.1);
    map
}

/// A sealed room: Wall on the outline of `r`, Floor inside, and a subfloor
/// under every tile of it, as on the base level's station.
fn room(map: &mut TileMap, r: Rect) {
    for y in r.min.1..=r.max.1 {
        for x in r.min.0..=r.max.0 {
            let edge = x == r.min.0 || x == r.max.0 || y == r.min.1 || y == r.max.1;
            let kind = if edge {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            let _ = map.set_tile(x, y, kind);
            let _ = map.set_subfloor(x, y, true);
        }
    }
}

/// A hole: no floor and no subfloor.
fn open(map: &mut TileMap, x: u16, y: u16) {
    let _ = map.set_tile(x, y, TileKind::Open);
    let _ = map.set_subfloor(x, y, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels() -> Levels {
        demo_station_levels(TileMap::filled(180, 180, TileKind::Floor))
    }

    #[test]
    fn the_station_spans_levels_minus_one_to_one() {
        let levels = levels();
        assert_eq!((levels.lowest(), levels.highest()), (-1, 1));
        assert_eq!(levels.size(), (180, 180));
        assert_eq!(levels.get(-1).unwrap().tile_map.underlay(), Underlay::Space);
        assert_eq!(levels.get(1).unwrap().tile_map.underlay(), Underlay::Open);
    }

    #[test]
    fn the_decks_are_sealed_rooms_in_space() {
        let levels = levels();
        let lower = &levels.get(-1).unwrap().tile_map;
        assert_eq!(lower.tile(92, 80), Some(TileKind::Wall));
        assert_eq!(lower.tile(93, 80), Some(TileKind::Floor));
        assert_eq!(lower.tile(91, 80), Some(TileKind::Space));
        assert_eq!(lower.tile(LADDER.0, LADDER.1), Some(TileKind::Ladder));
        let upper = &levels.get(1).unwrap().tile_map;
        assert_eq!(upper.tile(66, 80), Some(TileKind::Wall));
        assert_eq!(upper.tile(10, 10), Some(TileKind::Space));
    }

    #[test]
    fn the_upper_deck_has_a_hole_and_a_stairwell() {
        let levels = levels();
        let upper = &levels.get(1).unwrap().tile_map;
        let mut open = 0;
        for y in 0..upper.height() {
            for x in 0..upper.width() {
                if upper.tile(x, y) == Some(TileKind::Open) {
                    assert!(!upper.has_subfloor(x, y));
                    open += 1;
                }
            }
        }
        assert_eq!(open, 3 * 2 + 1);
        assert_eq!(upper.tile(STAIRWELL.0, STAIRWELL.1), Some(TileKind::Open));
        // The stairs land on floor.
        assert_eq!(
            upper.tile(STAIRWELL.0, STAIRWELL.1 - 1),
            Some(TileKind::Floor)
        );
    }

    #[test]
    fn stairs_and_a_ladder_join_the_levels() {
        let levels = levels();
        let base = &levels.get(0).unwrap().tile_map;
        let (sx, sy) = STAIRWELL;
        assert_eq!(base.tile(sx, sy), Some(TileKind::Stairs));
        assert_eq!(base.heading(sx, sy), Heading::N);
        assert_eq!(base.tile(LADDER.0, LADDER.1), Some(TileKind::Ladder));
    }
}
