//! The station's corners in shapes (`docs/design/shaped-walls.md`): those of
//! the hull slanted, those of walls that stick out into a room rounded, and
//! a curve in every room's corner, which takes a tile of its floor.
//!
//! Worked out from the finished station, so no floor plan has to say it: a
//! corner with anything on it, over it or used from it stays square.

use std::collections::BTreeSet;

use crate::game::front::Access;
use crate::game::grid::GridId;
use crate::game::level::Level;
use crate::game::objects::covered_tiles;
use crate::game::read;
use crate::game::world::{
    corner_turn, wall_of, Heading, Position, ShapeForm, TileKind, TileMap, TileShape, BESIDE,
};
use crate::game::GameEngine;

/// The kinds a corner joins.
fn is_wall(kind: Option<TileKind>) -> bool {
    matches!(kind, Some(TileKind::Wall | TileKind::Window))
}

/// Whether `kind` is part of a room: its floor or what stands on it, not a
/// way out of it.
fn is_inside(kind: Option<TileKind>) -> bool {
    use TileKind::{Airlock, Door, Ladder, Open, Space, Stairs};
    let out = matches!(kind, Some(Airlock | Door | Ladder | Open | Space | Stairs));
    kind.is_some() && !is_wall(kind) && !out
}

/// The tile `(dx, dy)` from `(x, y)`.
fn beside(map: &TileMap, (x, y): (u16, u16), (dx, dy): (i16, i16)) -> Option<TileKind> {
    map.tile(x.checked_add_signed(dx)?, y.checked_add_signed(dy)?)
}

/// The turn of the corner whose two sides alone are walls, by where it is
/// solid (0 at the lower left, on clockwise); `None` where that isn't so.
fn corner(map: &TileMap, at: (u16, u16)) -> Option<u8> {
    corner_turn(BESIDE.map(|by| is_wall(beside(map, at, by))))
}

/// The three tiles off the open sides of a corner of `turn`: beside it, and
/// the one past both.
fn open_sides(map: &TileMap, at: (u16, u16), turn: u8) -> [Option<TileKind>; 3] {
    let (dx, dy) = [(1, -1), (1, 1), (-1, 1), (-1, -1)][usize::from(turn)];
    [(dx, 0), (0, dy), (dx, dy)].map(|by| beside(map, at, by))
}

/// Whether anything hangs on a wall over the tile at `(x, y)`.
fn has_fixture(map: &TileMap, (x, y): (u16, u16)) -> bool {
    Heading::ALL
        .iter()
        .any(|&side| map.fixture((x, y, side)).is_some())
}

/// What becomes of the tile at `at`, if it is a corner to shape. `taken` are
/// the floor tiles something needs.
fn shaped(map: &TileMap, at: (u16, u16), taken: &BTreeSet<(u16, u16)>) -> Option<TileShape> {
    let turn = corner(map, at)?;
    let open = open_sides(map, at, turn);
    let form = match map.tile(at.0, at.1)? {
        TileKind::Wall if open[..2] == [Some(TileKind::Space); 2] => ShapeForm::Slant,
        TileKind::Wall if open == [Some(TileKind::Floor); 3] => {
            let hung = map.fixtures().keys().any(|&f| wall_of(f) == Some(at));
            (!hung).then_some(ShapeForm::Round)?
        }
        TileKind::Floor if open[..2].iter().all(|&k| is_inside(k)) && !is_wall(open[2]) => {
            let free = !taken.contains(&at) && !has_fixture(map, at);
            free.then_some(ShapeForm::Hollow)?
        }
        _ => return None,
    };
    Some(TileShape::new(form, turn, false))
}

/// Shape every corner of `level` that can be; `taken` are the floor tiles
/// something needs.
fn shape_level(level: &mut Level, taken: &BTreeSet<(u16, u16)>) {
    let map = &mut level.tile_map;
    let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
    // All worked out before any is changed.
    let found: Vec<_> = tiles
        .filter_map(|at| Some((at, shaped(map, at, taken)?)))
        .collect();
    for ((x, y), shape) in found {
        let _ = map.set_tile(x, y, TileKind::Wall);
        let _ = map.set_shape(x, y, Some(shape));
    }
}

/// The floor tiles of level `z` of the station that must stay: with
/// something or someone on them, part of a stockpile, the only place
/// something can be used from, or round something of several tiles.
fn taken(engine: &GameEngine, z: i16) -> BTreeSet<(u16, u16)> {
    let here = |p: &Position| (p.grid, p.z) == (GridId::PRIMARY, z);
    let on = read::with::<Position>(&engine.ecs).map(|(_, p)| *p);
    let mut out: BTreeSet<_> = on.filter(here).map(|p| p.xy()).collect();
    if let Some(level) = engine.grids().primary().level(z) {
        out.extend(level.stockpiles.keys());
        let (map, defs) = (&level.tile_map, engine.defs());
        for (x, y) in (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y))) {
            let used = map
                .tile(x, y)
                .filter(|&k| defs.tile(k).heading.has_heading());
            let stands = used
                .and_then(|_| Access::at(defs, map, x, y))
                .map(|f| f.stands(defs, level, (x, y)));
            if let Some([(only, _)]) = stands.as_deref() {
                out.insert(*only);
            }
        }
    }
    let mut objects: Vec<Position> = covered_tiles(&engine.ecs).into_iter().collect();
    objects.retain(here);
    for at in objects {
        let near = |v: u16| v.saturating_sub(1)..=v + 1;
        out.extend(near(at.y).flat_map(|y| near(at.x).map(move |x| (x, y))));
    }
    out
}

/// Shape the station's corners, on all its levels. Its air is put in anew
/// after it: a shaped tile has less room.
pub(crate) fn shape_station(engine: &mut GameEngine) {
    let zs: Vec<i16> = engine.grids().primary().levels.zs().collect();
    for z in zs {
        let taken = taken(engine, z);
        if let Some(level) = engine.grids_mut().primary_mut().level_mut(z) {
            shape_level(level, &taken);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::pathfinding::find_path_out;

    /// How many corners of each form the station has.
    fn count(engine: &GameEngine, form: ShapeForm) -> usize {
        let levels = engine.grids().primary().levels.iter();
        let shapes = levels.flat_map(|(_, l)| l.tile_map.shapes().values());
        shapes.filter(|s| s.form() == form).count()
    }

    #[test]
    fn the_station_has_shaped_corners_and_keeps_its_air() {
        let mut engine = GameEngine::new_demo_scene();
        assert!(count(&engine, ShapeForm::Slant) >= 8);
        assert!(count(&engine, ShapeForm::Hollow) >= 40);
        for _ in 0..600 {
            engine.tick();
        }
        for (z, level) in engine.grids().primary().levels.iter() {
            let map = &level.tile_map;
            for (&(x, y), shape) in map.shapes() {
                if shape.form() != ShapeForm::Hollow {
                    continue;
                }
                let kpa = level.atmos.air_at(map, x, y).pressure_pa() / 1000;
                assert!(kpa > 80, "({x}, {y}) on {z} has {kpa} kPa");
            }
        }
    }

    /// Life support fills a rounded corner no fuller than the room, which
    /// would keep the air moving, and every level stepping, for good.
    #[test]
    fn the_stations_air_comes_to_rest() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..600 {
            engine.tick();
        }
        let at_rest = |e: &GameEngine| {
            let mut levels = e.grids().iter().flat_map(|g| g.levels.iter());
            levels.all(|(_, l)| l.atmos.settled(&l.tile_map))
        };
        let mut rested = 0;
        for _ in 0..100 {
            engine.tick();
            rested += u32::from(at_rest(&engine));
        }
        assert!(rested > 50, "at rest after {rested} of 100 ticks");
    }

    /// Nothing is cut off by a tile less of floor.
    #[test]
    fn every_floor_of_the_station_can_still_be_reached() {
        let engine = GameEngine::new_demo_scene();
        let from = engine.player_position().unwrap();
        let defs = engine.defs();
        let map = &engine.grids().primary().level(0).unwrap().tile_map;
        for &(x, y) in map.shapes().keys() {
            for (dx, dy) in BESIDE {
                let (x, y) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
                if map.tile(x, y) == Some(TileKind::Floor) {
                    let to = Position::primary(x, y);
                    let path = find_path_out(engine.grids(), defs, from, to, true);
                    assert!(path.is_some(), "no way to {to:?}");
                }
            }
        }
    }
}
