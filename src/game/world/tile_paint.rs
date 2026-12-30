//! What a floor plate is painted: a sparse map, since most are plain.
//! Paint is only a look; nothing in the game acts on it. It belongs to
//! the plate, so what is built on the plate hides it and leaves it, and
//! taking the plate up takes it too.

use serde::{Deserialize, Serialize};

use super::{FloorArt, Heading, TileKind, TileMap};
use crate::game::defs::{PaintColorId, PaintPatternId};

/// The paint on one floor plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Paint {
    /// The whole plate's colour; `None` for bare metal.
    pub floor: Option<PaintColorId>,
    /// What is drawn over that.
    pub marking: Option<Marking>,
    /// The piece of an emblem or of some words over both.
    #[serde(default)]
    pub art: Option<FloorArt>,
}

/// A pattern painted on a plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Marking {
    /// Its shape.
    pub pattern: PaintPatternId,
    /// Which way it is turned; north is as `paint.ron` describes it.
    pub turn: Heading,
    /// Its colour.
    pub color: PaintColorId,
}

impl Paint {
    /// Whether there is none.
    pub fn is_plain(self) -> bool {
        self == Paint::default()
    }
}

impl TileKind {
    /// Whether it is a floor plate or stands on one. A turret hung outside
    /// does not, though its kind may: [`TileMap::takes_paint`].
    pub fn has_floor_plate(self) -> bool {
        !self.hangs_on_hull()
            && !matches!(
                self,
                TileKind::Ground
                    | TileKind::Space
                    | TileKind::Subfloor
                    | TileKind::Open
                    | TileKind::AsteroidRock
                    | TileKind::OreVein
            )
    }
}

impl TileMap {
    /// The paint on the floor plate at `(x, y)`; plain when it has none.
    pub fn paint(&self, x: u16, y: u16) -> Paint {
        self.paint.get(&(x, y)).copied().unwrap_or_default()
    }

    /// Whether there is a floor plate at `(x, y)` to paint.
    pub fn takes_paint(&self, x: u16, y: u16) -> bool {
        self.tile(x, y).is_some_and(|kind| {
            kind.has_floor_plate() && (kind != TileKind::LaserTurret || self.has_subfloor(x, y))
        })
    }

    /// Paint the floor plate at `(x, y)`; plain takes the paint off. An
    /// error where there is no plate.
    pub fn set_paint(&mut self, x: u16, y: u16, paint: Paint) -> Result<(), &'static str> {
        if !self.takes_paint(x, y) {
            return Err("set_paint where there is no floor plate");
        }
        if self.paint(x, y) == paint {
            return Ok(());
        }
        match paint.is_plain() {
            true => self.paint.remove(&(x, y)),
            false => self.paint.insert((x, y), paint),
        };
        self.changed();
        Ok(())
    }

    /// Every painted tile, by `(x, y)`.
    pub fn painted(&self) -> &std::collections::BTreeMap<(u16, u16), Paint> {
        &self.paint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Paint = Paint {
        floor: Some(PaintColorId(5)),
        marking: None,
        art: None,
    };

    #[test]
    fn paint_stays_under_what_is_built_and_goes_with_the_plate() {
        let mut map = TileMap::new(4, 4);
        let before = map.generation();
        map.set_paint(1, 1, RED).unwrap();
        assert!(map.generation() > before, "consumers see the change");
        for kind in [TileKind::Table, TileKind::Wall, TileKind::Floor] {
            map.set_tile(1, 1, kind).unwrap();
            assert_eq!(map.paint(1, 1), RED, "under a {kind:?}");
        }
        map.set_tile(1, 1, TileKind::Subfloor).unwrap();
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        assert!(map.painted().is_empty(), "a new plate is plain");
    }

    #[test]
    fn painting_plain_takes_it_off_and_the_same_again_changes_nothing() {
        let mut map = TileMap::new(4, 4);
        map.set_paint(1, 1, RED).unwrap();
        let once = map.generation();
        map.set_paint(1, 1, RED).unwrap();
        assert_eq!(map.generation(), once);
        map.set_paint(1, 1, Paint::default()).unwrap();
        assert!(map.painted().is_empty());
    }

    #[test]
    fn only_a_floor_plate_takes_paint() {
        let mut map = TileMap::new(4, 4);
        map.set_tile(1, 1, TileKind::Space).unwrap();
        map.set_tile(2, 1, TileKind::LaserTurret).unwrap();
        assert!(map.set_paint(1, 1, RED).is_err());
        assert!(map.set_paint(2, 1, RED).is_err(), "it hangs outside");
        assert!(map.set_paint(9, 9, RED).is_err());
        map.set_subfloor(2, 1, true).unwrap();
        assert!(map.set_paint(2, 1, RED).is_ok());
    }
}
