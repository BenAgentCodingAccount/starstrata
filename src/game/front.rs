//! The sides things are used from (`used_from` in `tiles.ron`): machines,
//! the helm, the recharger and the body scanner from their front only,
//! lockers from every side but the back, all else (storage, beds) from all
//! round. A corner counts with the side it is on. Building, mending and
//! taking a thing apart go on from any side.
//!
//! A side is *open* when someone can stand there with no furniture in the
//! way. What has none open among those it is used from can still be built,
//! with a warning.

use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::facing::builds;
use crate::game::grid::{Grid, Grids};
use crate::game::heading::{Heading, UsedFrom};
use crate::game::level::Level;
use crate::game::pathfinding::crew_can_stand;
use crate::game::world::{TileKind, TileMap};

/// The sides a thing standing somewhere is used from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Access {
    /// Which, by the way it faces.
    pub from: UsedFrom,
    /// The way it faces.
    pub facing: Heading,
}

impl Access {
    /// Those of a `kind` facing `facing`.
    pub fn of(defs: &Defs, kind: TileKind, facing: Heading) -> Self {
        let from = defs.tile(kind).heading.used_from;
        Self { from, facing }
    }

    /// Those of the thing on the tile `(x, y)` of `map`.
    pub fn at(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Self> {
        Some(Self::of(defs, map.tile(x, y)?, map.heading(x, y)))
    }

    /// The sides, its front first.
    pub fn sides(self) -> impl Iterator<Item = Heading> {
        [0, 1, 3, 2]
            .into_iter()
            .map(move |turns| self.facing.turned(turns))
            .filter(move |&side| match self.from {
                UsedFrom::Any => true,
                UsedFrom::Front => side == self.facing,
                UsedFrom::NotBack => side != self.facing.opposite(),
            })
    }

    /// Whether someone on the tile `user` can use it, on the tile `thing`
    /// next to theirs.
    pub fn reaches(self, thing: (u16, u16), user: (u16, u16)) -> bool {
        let away = |to: u16, from: u16| i32::from(to) - i32::from(from);
        let (dx, dy) = (away(user.0, thing.0), away(user.1, thing.1));
        let ahead = dx * i32::from(self.facing.dx()) + dy * i32::from(self.facing.dy());
        match self.from {
            UsedFrom::Any => true,
            UsedFrom::Front => ahead > 0,
            UsedFrom::NotBack => ahead >= 0,
        }
    }

    /// What someone using it from a wrong side is told.
    pub const fn wrong_side(self) -> &'static str {
        match self.from {
            UsedFrom::NotBack => "Not from behind",
            _ => "Use it from the front",
        }
    }

    /// The tiles to use it from, on `at` of `level`, each with the side it
    /// is on: those anyone can stand on, without the ones with furniture if
    /// any other is left.
    pub fn stands(self, defs: &Defs, level: &Level, at: (u16, u16)) -> Vec<((u16, u16), Heading)> {
        let mut stands: Vec<_> = self
            .sides()
            .filter_map(|side| Some((side.step(at.0, at.1)?, side)))
            .filter(|&((x, y), _)| crew_can_stand(defs, level, x, y))
            .collect();
        let clear = |&((x, y), _): &((u16, u16), Heading)| {
            let kind = level.tile_map.tile(x, y);
            !kind.is_some_and(|k| defs.tile(k).heading.has_heading())
        };
        if stands.iter().any(clear) {
            stands.retain(clear);
        }
        stands
    }

    /// Whether any of its sides is open, on `at` of `level`.
    pub fn is_open(self, defs: &Defs, level: &Level, at: (u16, u16)) -> bool {
        self.stands(defs, level, at).iter().any(|&((x, y), _)| {
            let kind = level.tile_map.tile(x, y);
            !kind.is_some_and(|k| defs.tile(k).heading.has_heading())
        })
    }
}

/// Whether what `action` builds on `at`, facing `facing`, could not be
/// used: it is by hand, from some sides only, and none of them is open.
pub fn would_be_blocked(
    defs: &Defs,
    level: &Level,
    at: (u16, u16),
    action: SiteAction,
    facing: Option<Heading>,
) -> bool {
    builds(defs, action)
        .zip(facing)
        .is_some_and(|(kind, facing)| {
            let access = Access::of(defs, kind, facing);
            access.from != UsedFrom::Any && !access.is_open(defs, level, at)
        })
}

/// Turn everything used from some sides only, none of them open, to the
/// first way that opens one (south, north, east, then west); with none it
/// stays as it is. For the starting world.
pub fn turn_to_open(defs: &Defs, grids: &mut Grids) {
    for grid in grids.iter_mut() {
        turn_grid_to_open(defs, grid);
    }
}

/// [`turn_to_open`] for one grid, new in the world.
pub fn turn_grid_to_open(defs: &Defs, grid: &mut Grid) {
    for (_, level) in grid.levels.iter_mut() {
        for (at, facing) in better_ways(defs, level) {
            let _ = level.tile_map.set_heading(at.0, at.1, facing);
        }
    }
}

/// What on `level` is blocked but would not be facing another way, and that
/// way.
fn better_ways(defs: &Defs, level: &Level) -> Vec<((u16, u16), Heading)> {
    let map = &level.tile_map;
    let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
    tiles
        .filter_map(|(x, y)| {
            let access = Access::at(defs, map, x, y)?;
            let open = |facing| Access { facing, ..access }.is_open(defs, level, (x, y));
            if access.from == UsedFrom::Any || open(access.facing) {
                return None;
            }
            let way = Heading::ALL.into_iter().find(|&facing| open(facing))?;
            Some(((x, y), way))
        })
        .collect()
}

#[cfg(test)]
mod tests;
