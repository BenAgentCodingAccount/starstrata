//! Whether a shot would put someone at risk who is not its target:
//! friends in the line of fire or close beside it, bystanders right in it.
//! Everyone nobody possesses asks before pulling the trigger
//! ([`super::combat`]), and so do turrets. The numbers are
//! `handling.ron`'s `ai`.

use bevy_ecs::world::World;

use super::foes::{everyone_adrift, Fighter};
use crate::game::defs::Defs;
use crate::game::grid::{GridOwner, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::path::Point;
use crate::game::medical::is_lying;
use crate::game::sight::{in_sight_across, in_sight_of};
use crate::game::world::Position;

/// Who a shot would put at risk: a friend is worse than a bystander.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    Clear,
    Neutral,
    Friend,
}

/// A shot someone may take.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    /// Who shoots, by `PersistId`; a turret's is nobody's.
    pub shooter: u64,
    pub side: GridOwner,
    pub from: Position,
    pub to: Position,
    /// How far off it may go to either side, in hundredths of a degree.
    pub spread: u32,
}

/// Who of `fighters`, and of those adrift, the shot `line` puts at risk.
/// Someone lying is not hit by a shot aimed at another, and someone out of
/// sight of the shooter is behind a wall.
pub fn risk(world: &World, grids: &Grids, fighters: &[Fighter], line: &Line) -> Risk {
    match offset(grids, line.from, line.to) {
        Some(way) => risk_towards(world, grids, fighters, line, way),
        None => Risk::Clear,
    }
}

/// [`risk`] of a shot that leaves `line.from` by `way`, in the tile space
/// of its grid, wherever `line.to` is.
pub fn risk_towards(
    world: &World,
    grids: &Grids,
    fighters: &[Fighter],
    line: &Line,
    (ax, ay): Point,
) -> Risk {
    /// Hundredths of a degree in a radian.
    const RADIAN: i64 = 5730;
    let defs = world.resource::<Defs>();
    let ai = &defs.handling.ai;
    let long = (ax * ax + ay * ay).isqrt().max(1);
    let past = long + i64::from(ai.beyond_tiles) * TILE;
    let level = grids.world_level(line.from);
    // Whether the shot could hit someone of `side` who is `(x, y)` off.
    let endangers = |side: GridOwner, (x, y): Point| {
        let along = ((i128::from(x) * i128::from(ax) + i128::from(y) * i128::from(ay))
            / i128::from(long)) as i64;
        let beside = ((i128::from(x) * i128::from(ay) - i128::from(y) * i128::from(ax))
            / i128::from(long)) as i64;
        // Behind the shooter, or past where it matters.
        if along < 0 || along > past || (along == 0 && beside != 0) {
            return None;
        }
        let hundredths = |v: u32| i64::from(v) * TILE / 100;
        let friend = side == line.side;
        let near = if friend {
            // The shot wanders further off the further it goes.
            hundredths(ai.friend_gap) + along * i64::from(line.spread) / RADIAN / 2
        } else {
            hundredths(ai.neutral_gap)
        };
        let risk = if friend { Risk::Friend } else { Risk::Neutral };
        (beside.abs() <= near).then_some(risk)
    };
    let spared = |id: u64, side: GridOwner| id != line.shooter && !line.side.is_hostile_to(side);
    let standing = fighters
        .iter()
        .filter(|f| spared(f.id, f.side) && grids.world_level(f.at) == level)
        .filter_map(|f| {
            let risk = endangers(f.side, offset(grids, line.from, f.at)?)?;
            let hit = !is_lying(world, f.who)
                && (f.at == line.from || in_sight_across(defs, grids, line.from, f.at));
            hit.then_some(risk)
        });
    let sector = grids.sector_of(line.from.grid);
    let adrift = everyone_adrift(world);
    let adrift = adrift
        .iter()
        .filter(|f| spared(f.id, f.side))
        .filter(|f| Some(f.body.z) == level && f.body.sector == sector)
        .filter_map(|f| {
            let at = (f.body.x, f.body.y);
            let risk = endangers(f.side, offset_to(grids, line.from, at)?)?;
            in_sight_of(defs, grids, line.from, at, None).then_some(risk)
        });
    standing.chain(adrift).max().unwrap_or(Risk::Clear)
}

/// The way from the middle of tile `from` to the middle of tile `to`, in the
/// tile space of `from`'s grid.
pub fn offset(grids: &Grids, from: Position, to: Position) -> Option<Point> {
    if grids.sector_of(from.grid) != grids.sector_of(to.grid) {
        return None;
    }
    offset_to(grids, from, grids.middle_of(to)?)
}

/// [`offset`] to the point `(x, y)` of the sector.
pub fn offset_to(grids: &Grids, from: Position, (x, y): Point) -> Option<Point> {
    let (x, y) = grids.get(from.grid)?.transform.from_parent(x, y);
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    Some((x - middle(from.x), y - middle(from.y)))
}
