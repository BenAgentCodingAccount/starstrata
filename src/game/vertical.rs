//! What passes between levels, and the ways people move between them
//! (`docs/design/z-levels.md`, *What passes between levels* and *Ways
//! between levels*). Pure simulation.
//!
//! - [`passes`] answers every "does X go through this floor" question.
//! - [`vertical_moves`] lists the moves off a tile to another level. Player
//!   movement, climbing and crew pathfinding all read it, so a new way
//!   between levels is one new case here.
//! - [`fall_target`] is where a thing standing on a hole drops to.

use crate::game::defs::Defs;
use crate::game::grid::{Grid, Grids};
use crate::game::heading::Heading;
use crate::game::pathfinding::crew_can_stand;
use crate::game::sight::{roofed_tiles, room_parts};
use crate::game::world::{Position, TileKind};

/// Something that may pass down through a floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    /// People, crew and loose items, falling.
    Fall,
    /// Air.
    Air,
    /// Light.
    Light,
    /// Sight: seeing the level below.
    Sight,
}

/// How many levels below their own the player sees through holes, and the
/// look window describes (`docs/design/z-levels.md`, *Drawing*).
pub const SEE_BELOW_LEVELS: u8 = 3;

/// Whether `what` passes between `(x, y)` on level `lower_z` and the same
/// tile on the level above. It reads the floor of the upper tile: its kind's
/// `vertical` rules in the definitions. With no level above, nothing passes.
pub fn passes(grid: &Grid, defs: &Defs, x: u16, y: u16, lower_z: i16, what: Through) -> bool {
    let Some(upper_z) = lower_z.checked_add(1) else {
        return false;
    };
    let Some(kind) = grid.level(upper_z).and_then(|l| l.tile_map.tile(x, y)) else {
        return false;
    };
    let vertical = defs.tile(kind).vertical;
    match what {
        Through::Fall => vertical.fall,
        Through::Air => vertical.air,
        Through::Light => vertical.light,
        Through::Sight => vertical.sight,
    }
}

/// Every tile `(x, y)`, row-major, where `what` passes between level
/// `lower_z` and the level above ([`passes`] for each), except where Space
/// lies over a roofed tile ([`crate::game::sight::roofed_tiles`]): a sealed
/// room's roof is a ceiling, so light from inside never leaks up through
/// it, nor light from above down into it. Empty when there is no level
/// above. Scans both levels, so callers cache it by their
/// [`crate::game::world::TileMap::generation`]s.
pub fn openings(grid: &Grid, defs: &Defs, lower_z: i16, what: Through) -> Vec<(u16, u16)> {
    let Some(upper) = lower_z.checked_add(1).and_then(|z| grid.level(z)) else {
        return Vec::new();
    };
    if grid.level(lower_z).is_none() {
        return Vec::new();
    }
    // Which kinds let `what` through, looked up once.
    let mut lets_through = [false; TileKind::ALL.len()];
    for kind in TileKind::ALL {
        let v = defs.tile(kind).vertical;
        lets_through[kind as usize] = match what {
            Through::Fall => v.fall,
            Through::Air => v.air,
            Through::Light => v.light,
            Through::Sight => v.sight,
        };
    }
    let map = &upper.tile_map;
    let width = usize::from(map.width());
    let (tiles, _) = map.cells();
    // Under Space, a roofed tile is shut off. Found only when Space lets
    // `what` through at all.
    let roofed = match grid.level(lower_z) {
        Some(lower) if lets_through[TileKind::Space as usize] => {
            roofed_tiles(&lower.tile_map, &room_parts(defs))
        }
        _ => Vec::new(),
    };
    tiles
        .iter()
        .enumerate()
        .filter(|(i, kind)| {
            lets_through[**kind as usize]
                && !(**kind == TileKind::Space && roofed.get(*i) == Some(&true))
        })
        .map(|(i, _)| ((i % width) as u16, (i / width) as u16))
        .collect()
}

/// Whether level `z` of `grid` has gravity. Always true for now; it becomes
/// data per grid or per level when floating arrives.
pub fn has_gravity(_grid: &Grid, _z: i16) -> bool {
    true
}

/// A way between levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalWay {
    /// Walking up or down stairs.
    Stairs,
    /// Climbing a ladder.
    Ladder,
}

impl VerticalWay {
    /// The pathfinding cost of the move: a ladder is slower than stairs.
    pub const fn path_cost(self) -> u32 {
        match self {
            VerticalWay::Stairs => 1,
            VerticalWay::Ladder => 2,
        }
    }
}

/// The tile kind at `at`, if its level and tile exist.
fn kind_at(grid: &Grid, at: Position) -> Option<TileKind> {
    grid.level(at.z)?.tile_map.tile(at.x, at.y)
}

/// `at` moved one tile toward `heading` and `dz` levels up.
fn offset(at: Position, heading: Heading, dz: i16) -> Option<Position> {
    let x = u16::try_from(i32::from(at.x) + i32::from(heading.dx())).ok()?;
    let y = u16::try_from(i32::from(at.y) + i32::from(heading.dy())).ok()?;
    Some(Position::new(at.grid, x, y, at.z.checked_add(dz)?))
}

/// Whether crew (and so a walking player) can stand on `at`.
fn enterable(grid: &Grid, defs: &Defs, at: Position) -> bool {
    grid.level(at.z)
        .is_some_and(|l| crew_can_stand(defs, l, at.x, at.y))
}

/// The uphill heading of the stairs at `at`, if that tile is stairs.
pub fn stairs_uphill(grid: &Grid, at: Position) -> Option<Heading> {
    let map = &grid.level(at.z)?.tile_map;
    (map.tile(at.x, at.y)? == TileKind::Stairs).then(|| map.heading(at.x, at.y))
}

/// Whether a step from `at` toward `heading` goes up the stairs `at` is
/// on, instead of along the level: the stairs' uphill heading is `heading`.
pub fn climbs_stairs(grid: &Grid, at: Position, heading: Heading) -> bool {
    stairs_uphill(grid, at) == Some(heading)
}

/// Where walking up the stairs at `from` lands: one tile uphill, one level
/// up. Needs headroom (the tile above the stairs lets a fall through, so
/// nothing is in the way) and a landing that can be entered.
pub fn stairs_up(grid: &Grid, defs: &Defs, from: Position) -> Option<Position> {
    let uphill = stairs_uphill(grid, from)?;
    if !passes(grid, defs, from.x, from.y, from.z, Through::Fall) {
        return None;
    }
    let landing = offset(from, uphill, 1)?;
    enterable(grid, defs, landing).then_some(landing)
}

/// Whether the ladder at `at` joins a ladder on the level above and on the
/// level below: `(up, down)`. Not a ladder: `(false, false)`.
pub fn ladder_ends(grid: &Grid, at: Position) -> (bool, bool) {
    if kind_at(grid, at) != Some(TileKind::Ladder) {
        return (false, false);
    }
    let ladder_at = |dz: i16| {
        at.z.checked_add(dz)
            .map(|z| Position::new(at.grid, at.x, at.y, z))
            .is_some_and(|p| kind_at(grid, p) == Some(TileKind::Ladder))
    };
    (ladder_at(1), ladder_at(-1))
}

/// Every move from `from` to another level, in a fixed order: up the
/// stairs, down stairs whose landing is `from` (uphill N, E, S, W), up the
/// ladder, down the ladder. Falling is not listed: nobody chooses it.
pub fn vertical_moves(grids: &Grids, defs: &Defs, from: Position) -> Vec<(Position, VerticalWay)> {
    let mut moves = Vec::new();
    let Some(grid) = grids.get(from.grid) else {
        return moves;
    };
    if let Some(landing) = stairs_up(grid, defs, from) {
        moves.push((landing, VerticalWay::Stairs));
    }
    for uphill in [Heading::N, Heading::E, Heading::S, Heading::W] {
        let Some(stairs) = offset(from, uphill.opposite(), -1) else {
            continue;
        };
        if stairs_uphill(grid, stairs) == Some(uphill)
            && stairs_up(grid, defs, stairs) == Some(from)
            && enterable(grid, defs, stairs)
        {
            moves.push((stairs, VerticalWay::Stairs));
        }
    }
    let (up, down) = ladder_ends(grid, from);
    for (joined, dz) in [(up, 1), (down, -1)] {
        if joined {
            let to = Position::new(from.grid, from.x, from.y, from.z + dz);
            if enterable(grid, defs, to) {
                moves.push((to, VerticalWay::Ladder));
            }
        }
    }
    moves
}

/// Where a step from `from` toward `heading` goes down stairs: the stairs
/// one tile that way and one level down, when `from` is their landing (one
/// of [`vertical_moves`]). The step is downhill: `heading` is the stairs'
/// uphill heading turned round.
pub fn stairs_down(
    grids: &Grids,
    defs: &Defs,
    from: Position,
    heading: Heading,
) -> Option<Position> {
    let below = offset(from, heading, -1)?;
    vertical_moves(grids, defs, from)
        .into_iter()
        .any(|(to, way)| way == VerticalWay::Stairs && to == below)
        .then_some(below)
}

/// Where climbing the ladder at `from` up (`up`) or down leads, if it joins
/// a ladder that way.
pub fn climb(grids: &Grids, defs: &Defs, from: Position, up: bool) -> Option<Position> {
    vertical_moves(grids, defs, from)
        .into_iter()
        .find(|(to, way)| *way == VerticalWay::Ladder && (to.z > from.z) == up)
        .map(|(to, _)| to)
}

/// Where a thing standing at `at` falls to this tick: the same tile one
/// level down, when its floor lets a fall through, there is gravity, and
/// the tile below does not block: neither its tile nor an object on it
/// ([`Level::is_blocked`](crate::game::level::Level::is_blocked)).
/// `None`: it stays where it is.
pub fn fall_target(grid: &Grid, defs: &Defs, at: Position) -> Option<Position> {
    let below_z = at.z.checked_sub(1)?;
    if !has_gravity(grid, at.z) || !passes(grid, defs, at.x, at.y, below_z, Through::Fall) {
        return None;
    }
    let below = grid.level(below_z)?;
    (!below.is_blocked(at.x, at.y)).then(|| Position::new(at.grid, at.x, at.y, below_z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::{GridId, GridTransform};
    use crate::game::level::{Level, Levels};
    use crate::game::world::{TileMap, Underlay};

    fn defs() -> &'static Defs {
        Defs::builtin()
    }

    /// A 10×10 grid with level 0 all Floor and level 1 all Floor over Open.
    fn two_levels() -> Grids {
        let lower = TileMap::filled(10, 10, TileKind::Floor);
        let mut upper = TileMap::filled(10, 10, TileKind::Floor);
        upper.set_underlay(Underlay::Open);
        let levels =
            Levels::from_levels(0, vec![Level::new(lower), Level::new(upper)]).expect("same size");
        let mut grids = Grids::new();
        let id = grids.spawn_grid(levels, GridTransform::default(), true);
        assert_eq!(id, GridId::PRIMARY);
        grids
    }

    fn at(x: u16, y: u16, z: i16) -> Position {
        Position::new(GridId::PRIMARY, x, y, z)
    }

    fn set(grids: &mut Grids, p: Position, kind: TileKind) {
        grids
            .primary_mut()
            .level_mut(p.z)
            .unwrap()
            .tile_map
            .set_tile(p.x, p.y, kind)
            .unwrap();
    }

    /// Stairs at (5, 5) on level 0 climbing north, with Open above them.
    fn stairwell() -> Grids {
        let mut grids = two_levels();
        set(&mut grids, at(5, 5, 0), TileKind::Stairs);
        grids
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_heading(5, 5, Heading::N)
            .unwrap();
        set(&mut grids, at(5, 5, 1), TileKind::Open);
        grids
    }

    #[test]
    fn open_lets_everything_through_and_a_ladder_holds_you_up() {
        let mut grids = two_levels();
        set(&mut grids, at(1, 1, 1), TileKind::Open);
        set(&mut grids, at(2, 1, 1), TileKind::Ladder);
        let grid = grids.primary();
        let all = [Through::Fall, Through::Air, Through::Light, Through::Sight];
        for what in all {
            assert!(passes(grid, defs(), 1, 1, 0, what), "{what:?} through Open");
            assert!(
                !passes(grid, defs(), 3, 1, 0, what),
                "{what:?} through Floor"
            );
        }
        assert!(!passes(grid, defs(), 2, 1, 0, Through::Fall));
        assert!(passes(grid, defs(), 2, 1, 0, Through::Air));
        // Nothing passes up out of the top level.
        assert!(!passes(grid, defs(), 1, 1, 1, Through::Air));
    }

    #[test]
    fn openings_list_every_tile_that_lets_it_through() {
        let mut grids = two_levels();
        set(&mut grids, at(4, 1, 1), TileKind::Open);
        set(&mut grids, at(2, 3, 1), TileKind::Ladder);
        let grid = grids.primary();
        assert_eq!(
            openings(grid, defs(), 0, Through::Air),
            vec![(4, 1), (2, 3)]
        );
        assert_eq!(openings(grid, defs(), 0, Through::Fall), vec![(4, 1)]);
        assert!(
            openings(grid, defs(), 1, Through::Air).is_empty(),
            "no level above"
        );
        assert!(
            openings(grid, defs(), -1, Through::Air).is_empty(),
            "no level below"
        );
    }

    #[test]
    fn stairs_lead_up_one_tile_uphill_and_back_down() {
        let grids = stairwell();
        let up = vertical_moves(&grids, defs(), at(5, 5, 0));
        assert_eq!(up, vec![(at(5, 4, 1), VerticalWay::Stairs)]);
        let down = vertical_moves(&grids, defs(), at(5, 4, 1));
        assert_eq!(down, vec![(at(5, 5, 0), VerticalWay::Stairs)]);
        assert!(climbs_stairs(grids.primary(), at(5, 5, 0), Heading::N));
        assert!(!climbs_stairs(grids.primary(), at(5, 5, 0), Heading::S));
        // Nowhere else on either level leads between them.
        assert!(vertical_moves(&grids, defs(), at(5, 6, 0)).is_empty());
        assert!(vertical_moves(&grids, defs(), at(5, 3, 1)).is_empty());
    }

    #[test]
    fn stairs_need_headroom_and_a_landing() {
        let mut grids = stairwell();
        set(&mut grids, at(5, 5, 1), TileKind::Floor);
        assert!(
            vertical_moves(&grids, defs(), at(5, 5, 0)).is_empty(),
            "no headroom"
        );
        let mut grids = stairwell();
        set(&mut grids, at(5, 4, 1), TileKind::Wall);
        assert!(
            vertical_moves(&grids, defs(), at(5, 5, 0)).is_empty(),
            "walled landing"
        );
    }

    #[test]
    fn ladders_join_ladders_above_and_below() {
        let mut grids = two_levels();
        set(&mut grids, at(3, 3, 0), TileKind::Ladder);
        set(&mut grids, at(3, 3, 1), TileKind::Ladder);
        set(&mut grids, at(4, 4, 0), TileKind::Ladder);
        let grid = grids.primary();
        assert_eq!(ladder_ends(grid, at(3, 3, 0)), (true, false));
        assert_eq!(ladder_ends(grid, at(3, 3, 1)), (false, true));
        assert_eq!(ladder_ends(grid, at(4, 4, 0)), (false, false));
        assert_eq!(climb(&grids, defs(), at(3, 3, 0), true), Some(at(3, 3, 1)));
        assert_eq!(climb(&grids, defs(), at(3, 3, 0), false), None);
        assert_eq!(climb(&grids, defs(), at(3, 3, 1), false), Some(at(3, 3, 0)));
        assert_eq!(climb(&grids, defs(), at(4, 4, 0), true), None);
    }

    #[test]
    fn things_fall_through_open_onto_what_they_can_enter() {
        let mut grids = two_levels();
        set(&mut grids, at(1, 1, 1), TileKind::Open);
        set(&mut grids, at(2, 2, 1), TileKind::Open);
        set(&mut grids, at(2, 2, 0), TileKind::Wall);
        let grid = grids.primary();
        assert_eq!(fall_target(grid, defs(), at(1, 1, 1)), Some(at(1, 1, 0)));
        assert_eq!(
            fall_target(grid, defs(), at(2, 2, 1)),
            None,
            "a wall holds it up"
        );
        assert_eq!(fall_target(grid, defs(), at(3, 3, 1)), None, "floor");
        assert_eq!(fall_target(grid, defs(), at(1, 1, 0)), None, "lowest level");
    }

    #[test]
    fn nothing_falls_onto_a_tile_an_object_blocks() {
        let mut grids = two_levels();
        set(&mut grids, at(1, 1, 1), TileKind::Open);
        grids
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .set_blocked_by_objects([(1, 1)]);
        assert_eq!(
            fall_target(grids.primary(), defs(), at(1, 1, 1)),
            None,
            "an object below (a reactor) holds it up"
        );
    }
}
