//! The demo station's levels above and below its base level
//! (`docs/design/z-levels.md`, phases 2 and 3).
//!
//! The station spans levels −1 to +1, all the size of the demo map:
//!
//! - **Level −1, the lower deck:** the reactor hall under engineering and the refinery, two
//!   rows of reactors ([`HALL_REACTORS`]) feeding engineering's network
//!   through a cable riser. Its underlay is Space (the station hangs in
//!   space). Apart from it, under the medbay: the morgue
//!   ([`crate::game::demo_scene::morgue`]).
//! - **Level 0:** the station from [`crate::game::demo_scene`].
//! - **Level +1, the upper deck:** a lounge over the galley and the crew quarters, with
//!   windows, a 3×2 hole ([`UPPER_DECK_HOLE`]) down to the quarters and a
//!   one-tile stairwell ([`STAIRWELL`]). A cable riser brings it power from
//!   the quarters. Its underlay is Open. On level 0
//!   and +1, taking up a floor and subfloor leaves a hole, Open
//!   ([`crate::game::construction::bare_tile`]); over Space below it is
//!   drawn as Space ([`crate::game::sight::shown_as`]).
//!
//! Outside the decks every level is Space. The ways between them: stairs on
//! level 0 at [`STAIRWELL`] climbing north to the upper deck, and a ladder
//! at [`LADDER`] on levels 0 and −1, and another from the medbay to the
//! morgue.

use crate::game::demo_scene::{
    airlock,
    morgue::MORGUE_PLAN,
    paint,
    plan::{lay_air_pipes, lay_water_pipes, Plan},
};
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

/// The lower deck's walls (level −1), under engineering and the refinery.
pub const LOWER_DECK: Rect = Rect {
    min: (72, 93),
    max: (100, 102),
};

/// The upper deck's walls (level +1), over the galley and the crew quarters.
pub const UPPER_DECK: Rect = Rect {
    min: (72, 78),
    max: (96, 88),
};

/// The hole in the upper deck's floor, over the crew quarters.
pub const UPPER_DECK_HOLE: Rect = Rect {
    min: (86, 82),
    max: (88, 83),
};

/// The upper deck's stairwell: Open on level +1, over the stairs up on
/// level 0. Their uphill heading is north, so they land on the upper deck's
/// floor at `(84, 84)`.
pub const STAIRWELL: (u16, u16) = (84, 85);

/// Where the ladder between the lower deck and engineering stands, on
/// levels −1 and 0.
pub const LADDER: (u16, u16) = (74, 100);

/// The reactors (entities) in the reactor hall on level −1: in rows either
/// side of the cable run at y 98 that takes their power to the riser at (86, 100).
pub const HALL_REACTORS: [(u16, u16); 22] = [
    (74, 97),
    (76, 97),
    (78, 97),
    (80, 97),
    (83, 97),
    (85, 97),
    (87, 97),
    (89, 97),
    (92, 97),
    (94, 97),
    (96, 97),
    (98, 97),
    (76, 100),
    (78, 100),
    (81, 100),
    (83, 100),
    (85, 100),
    (88, 100),
    (90, 100),
    (93, 100),
    (95, 100),
    (97, 100),
];

/// The lower deck, the reactor hall (the plan legend is in
/// [`crate::game::demo_scene::plan`]). The reactors stand on its floor
/// either side of the run at y 98; a run round the walls feeds its lights.
pub const LOWER_DECK_PLAN: Plan = Plan {
    origin: LOWER_DECK.min,
    rows: &[
        "#############################",
        "#==^===^=SSSSS=^=L==^====^==#",
        "#=V......................GV=#",
        "#=.........................=#",
        "#=.........................=#",
        "#===========================#",
        "#=.........................=#",
        "#=h...........R............=#",
        "#==v====v====v====v====v===v#",
        "#############################",
    ],
};

/// The upper deck, a lounge: windows north, tables, a card table and two
/// arcade cabinets, lockers on
/// the wall farthest from the stairs, the hole and
/// the stairwell (`_`), and the riser up from the quarters at (94, 85).
pub const UPPER_DECK_PLAN: Plan = Plan {
    origin: UPPER_DECK.min,
    rows: &[
        "####ooooo#######ooooo####",
        "#==^=====^=====^=====^==#",
        "#=V......a..a..........=#",
        "#=..TT.............TT..=#",
        "#=..TT........___..TT..<#",
        "#=............___......<#",
        "#=...c.................<#",
        "#=.........._.........R=#",
        "#=G..TTT........TTT....=#",
        "#==v====v=======v====v==#",
        "#########################",
    ],
};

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
    let mut base = Level::new(base);
    base.wired = airlock::rules();
    Levels::from_levels(-1, vec![Level::new(lower), base, Level::new(upper)])
        .expect("every demo level has the demo map's size")
}

/// Level −1: Space with the reactor hall in it.
fn lower_deck(w: u16, h: u16) -> TileMap {
    let mut map = TileMap::filled(w, h, TileKind::Space);
    map.set_underlay(Underlay::Space);
    LOWER_DECK_PLAN.draw(&mut map);
    MORGUE_PLAN.draw(&mut map);
    lay_air_pipes(&mut map);
    lay_water_pipes(&mut map);
    paint::paint_lower_deck(&mut map);
    paint::paint_morgue(&mut map);
    map
}

/// Level +1: Space with the upper deck in it, its hole and stairwell open.
fn upper_deck(w: u16, h: u16) -> TileMap {
    let mut map = TileMap::filled(w, h, TileKind::Space);
    map.set_underlay(Underlay::Open);
    UPPER_DECK_PLAN.draw(&mut map);
    lay_air_pipes(&mut map);
    lay_water_pipes(&mut map);
    paint::paint_upper_deck(&mut map);
    map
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
        assert_eq!(lower.tile(72, 98), Some(TileKind::Wall));
        assert_eq!(lower.tile(73, 98), Some(TileKind::Floor));
        assert_eq!(lower.tile(71, 98), Some(TileKind::Space));
        assert_eq!(lower.tile(LADDER.0, LADDER.1), Some(TileKind::Ladder));
        let upper = &levels.get(1).unwrap().tile_map;
        assert_eq!(upper.tile(72, 80), Some(TileKind::Wall));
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
