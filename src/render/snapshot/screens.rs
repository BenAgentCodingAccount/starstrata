//! The working wall screens of a level: where each picture is and what is
//! on it ([`Shown`]). Screens side by side that show the same are one.

use std::sync::Arc;

use crate::game::grid::GridId;
use crate::game::world::{Heading, Position, Shows};
use crate::game::GameEngine;
use crate::render::ui::holo::Shown;

/// One picture on a wall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenView {
    /// The tile in front of its wall, the one farthest up and left.
    pub at: (u16, u16),
    /// Which way its wall is from there.
    pub wall: Heading,
    /// How many tiles of the wall it is on.
    pub long: u8,
    /// What is on it.
    pub shown: Arc<Shown>,
}

/// The most tiles one picture is on.
const LONGEST: usize = 8;

/// The screens of level `z` of `grid` that have power, in the order they
/// hang.
pub(super) fn screens(engine: &GameEngine, grid: GridId, z: i16) -> Vec<ScreenView> {
    let Some(level) = engine.grids().get(grid).and_then(|g| g.level(z)) else {
        return Vec::new();
    };
    let mut faces: Vec<(Shows, Arc<Shown>)> = Vec::new();
    let mut out = Vec::new();
    for (&(x, y, wall), fixture) in level.tile_map.fixtures() {
        if !engine.defs().fixture(fixture.kind).screen {
            continue;
        }
        let here = Position { x, y, grid, z };
        let Some((shows, true)) = engine.screen(here, wall) else {
            continue;
        };
        let mut joined = engine.screens_joined(here, wall);
        joined.sort_by_key(|p| (p.y, p.x));
        // Each picture once, by its first tile.
        let Some(piece) = joined.chunks(LONGEST).find(|c| c[0] == here) else {
            continue;
        };
        let known = faces.iter().find(|(of, _)| *of == shows);
        let shown = known.map(|(_, shown)| Arc::clone(shown));
        let shown = shown.unwrap_or_else(|| {
            let face = Arc::new(Shown::new(engine.defs(), engine.face(grid, shows)));
            faces.push((shows, Arc::clone(&face)));
            face
        });
        out.push(ScreenView {
            at: (x, y),
            wall,
            long: piece.len() as u8,
            shown,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{Fixture, FixtureKind, TileKind};
    use crate::render::snapshot::build_snapshot;

    #[test]
    fn screens_in_a_row_are_one_picture_and_dark_ones_none() {
        let mut engine = GameEngine::new_with_test_room();
        let map = engine.tile_map_mut();
        for x in 2..6 {
            map.set_tile(x, 3, TileKind::Wall).unwrap();
        }
        let screen = Fixture::new(FixtureKind(2));
        for x in 2..5 {
            map.set_fixture((x, 4, Heading::N), Some(screen)).unwrap();
        }
        assert!(build_snapshot(&engine).screens.is_empty(), "no power");
        let power = &mut engine.base_level_mut().power;
        power.powered_fixtures = (2..5).map(|x| (x, 4, Heading::N)).collect();
        let shown = build_snapshot(&engine).screens;
        assert_eq!(shown.len(), 1);
        assert_eq!((shown[0].at, shown[0].long), ((2, 4), 3));
        assert!(!shown[0].shown.face.big.is_empty());
    }
}
