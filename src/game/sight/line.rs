//! Seeing across a level: how hard each tile is to see through, and
//! whether one tile is in sight of another. The window's view of the
//! possessed person (`render/sight/`) and the combat AI read the same
//! rule, so nobody sees what the player could not.

use crate::game::defs::Defs;
use crate::game::grid::{Grid, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::path::Path;
use crate::game::level::Level;
use crate::game::lighting::kind_blocks_light;
use crate::game::world::{Position, TileMap};

/// A tile nothing is seen through.
pub const OPAQUE: u8 = 255;

/// How hard tile `(x, y)` of `map` is to see through, 0 (clear) to
/// [`OPAQUE`]: what stops light stops sight, and a whole pane takes its
/// glass's share. (A broken one can be walked through, and seen through.)
/// Of one that fills only part of its tile, this is what is solid
/// ([`Path::stopped_in`] says whether a line meets that).
/// Off the map is opaque.
pub fn tile_opacity(defs: &Defs, map: &TileMap, x: u16, y: u16) -> u8 {
    let Some(kind) = map.tile(x, y) else {
        return OPAQUE;
    };
    let def = defs.tile(kind);
    if kind_blocks_light(def.blocks_light, map.state(x, y)) {
        return OPAQUE;
    }
    if def.walkable {
        return 0;
    }
    defs.glass_of(kind, map.material(x, y))
        .map_or(0, |glass| glass.opacity)
}

/// Whether tile `b` is in sight of tile `a` on `level`: a straight line
/// between their middles passes no opaque tile (glass doesn't stop it).
/// The same both ways: where the line runs exactly through a corner it is
/// tried from either end.
pub fn in_sight(defs: &Defs, level: &Level, a: (u16, u16), b: (u16, u16)) -> bool {
    clear(defs, level, a, b) || clear(defs, level, b, a)
}

/// The line from `a`'s middle to `b`'s passes only tiles that can be seen
/// through, between the two.
fn clear(defs: &Defs, level: &Level, a: (u16, u16), b: (u16, u16)) -> bool {
    let middle = |(x, y): (u16, u16)| {
        (
            i64::from(x) * TILE + TILE / 2,
            i64::from(y) * TILE + TILE / 2,
        )
    };
    let line = Path {
        a: middle(a),
        b: middle(b),
    };
    let cells = line.cells();
    let map = &level.tile_map;
    (1..cells.len().saturating_sub(1)).all(|i| {
        let (Ok(x), Ok(y)) = (u16::try_from(cells[i].x), u16::try_from(cells[i].y)) else {
            return false;
        };
        tile_opacity(defs, map, x, y) < OPAQUE || line.stopped_in(map, &cells, i).is_none()
    })
}

/// Whether tile `b` is in sight of tile `a`, on whichever grids of one
/// sector they are: both on the same world level, with no opaque tile of any
/// grid there on the line between their middles. Off a grid's map there is
/// nothing to stop it. The same both ways, as [`in_sight`] is.
pub fn in_sight_across(defs: &Defs, grids: &Grids, a: Position, b: Position) -> bool {
    if grids.world_level(a) != grids.world_level(b)
        || grids.sector_of(a.grid) != grids.sector_of(b.grid)
    {
        return false;
    }
    grids
        .middle_of(b)
        .is_some_and(|point| in_sight_of(defs, grids, a, point, Some(b)))
}

/// Whether `point` of the sector is in sight of tile `a`, at its world
/// level: someone adrift, on no tile, or the middle of tile `on`.
pub fn in_sight_of(
    defs: &Defs,
    grids: &Grids,
    a: Position,
    point: (i64, i64),
    on: Option<Position>,
) -> bool {
    let level = grids.world_level(a);
    let (Some(_), Some(from)) = (level, grids.middle_of(a)) else {
        return false;
    };
    let clear = |line: ((i64, i64), (i64, i64))| {
        grids
            .in_sector(grids.sector_of(a.grid))
            .all(|grid| !hidden_by(defs, grid, level, line, (Some(a), on)))
    };
    clear((from, point)) || clear((point, from))
}

/// Whether a tile of `grid` on world level `level` other than `ends` hides
/// one end of `line` (in the sector's space) from the other.
fn hidden_by(
    defs: &Defs,
    grid: &Grid,
    level: Option<i16>,
    (start, end): ((i64, i64), (i64, i64)),
    ends: (Option<Position>, Option<Position>),
) -> bool {
    let z = level.and_then(|l| l.checked_sub(grid.transform.level));
    let Some((z, level)) = z.and_then(|z| Some((z, grid.level(z)?))) else {
        return false;
    };
    let map = &level.tile_map;
    let line = Path {
        a: grid.transform.from_parent(start.0, start.1),
        b: grid.transform.from_parent(end.0, end.1),
    };
    let far = (
        i64::from(map.width()) * TILE,
        i64::from(map.height()) * TILE,
    );
    if line.inside((0, 0), far).is_none() {
        return false;
    }
    let cells = line.cells();
    (0..cells.len()).any(|i| {
        let (Ok(x), Ok(y)) = (u16::try_from(cells[i].x), u16::try_from(cells[i].y)) else {
            return false;
        };
        let at = Position::new(grid.id, x, y, z);
        map.in_bounds(x, y)
            && Some(at) != ends.0
            && Some(at) != ends.1
            && tile_opacity(defs, map, x, y) == OPAQUE
            && line.stopped_in(map, &cells, i).is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{TileKind, TileState};

    fn hall() -> Level {
        Level::new(TileMap::filled(12, 7, TileKind::Floor))
    }

    #[test]
    fn a_wall_hides_what_is_behind_it_and_glass_does_not() {
        let defs = Defs::builtin();
        let mut level = hall();
        assert!(in_sight(defs, &level, (1, 3), (10, 3)));
        level.tile_map.set_tile(5, 3, TileKind::Wall).unwrap();
        assert!(!in_sight(defs, &level, (1, 3), (10, 3)));
        assert!(!in_sight(defs, &level, (10, 3), (1, 3)), "both ways");
        assert!(in_sight(defs, &level, (1, 3), (5, 2)), "past its corner");
        level.tile_map.set_tile(5, 3, TileKind::Window).unwrap();
        assert!(in_sight(defs, &level, (1, 3), (10, 3)), "through glass");
    }

    #[test]
    fn a_closed_door_hides_and_an_open_one_does_not() {
        let defs = Defs::builtin();
        let mut level = hall();
        level.tile_map.set_tile(5, 3, TileKind::Door).unwrap();
        let door = |open| Some(TileState::Door { open });
        assert_eq!(level.tile_map.state(5, 3), door(false));
        assert!(!in_sight(defs, &level, (1, 3), (10, 3)));
        level.tile_map.set_state(5, 3, door(true).unwrap()).unwrap();
        assert!(in_sight(defs, &level, (1, 3), (10, 3)));
    }

    #[test]
    fn neighbours_and_oneself_are_always_in_sight() {
        let defs = Defs::builtin();
        let level = hall();
        assert!(in_sight(defs, &level, (3, 3), (3, 3)));
        assert!(in_sight(defs, &level, (3, 3), (4, 4)));
    }
}
