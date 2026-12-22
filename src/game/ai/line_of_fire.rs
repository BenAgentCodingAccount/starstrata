//! Whether a shot would put someone at risk who is not its target:
//! friends in the line of fire or close beside it, bystanders right in it.
//! Everyone nobody possesses asks before pulling the trigger
//! ([`super::combat`]), and so do turrets. The numbers are
//! `handling.ron`'s `ai`.

use bevy_ecs::world::World;

use super::foes::Fighter;
use crate::game::defs::Defs;
use crate::game::grid::{GridOwner, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::path::Point;
use crate::game::medical::is_lying;
use crate::game::sight::in_sight_across;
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

/// Who of `fighters` the shot `line` puts at risk. Someone lying is not
/// hit by a shot aimed at another, and someone out of sight of the
/// shooter is behind a wall.
pub fn risk(world: &World, grids: &Grids, fighters: &[Fighter], line: &Line) -> Risk {
    /// Hundredths of a degree in a radian.
    const RADIAN: i64 = 5730;
    let defs = world.resource::<Defs>();
    let ai = &defs.handling.ai;
    let Some((ax, ay)) = offset(grids, line.from, line.to) else {
        return Risk::Clear;
    };
    let long = (ax * ax + ay * ay).isqrt().max(1);
    let past = long + i64::from(ai.beyond_tiles) * TILE;
    let level = grids.world_level(line.from);
    fighters
        .iter()
        .filter(|f| f.id != line.shooter && !line.side.is_hostile_to(f.side))
        .filter(|f| grids.world_level(f.at) == level)
        .filter_map(|f| {
            let (x, y) = offset(grids, line.from, f.at)?;
            let along = ((i128::from(x) * i128::from(ax) + i128::from(y) * i128::from(ay))
                / i128::from(long)) as i64;
            let beside = ((i128::from(x) * i128::from(ay) - i128::from(y) * i128::from(ax))
                / i128::from(long)) as i64;
            // Behind the shooter, or past where it matters.
            if along < 0 || along > past || (along == 0 && beside != 0) {
                return None;
            }
            let hundredths = |v: u32| i64::from(v) * TILE / 100;
            let friend = f.side == line.side;
            let near = if friend {
                // The shot wanders further off the further it goes.
                hundredths(ai.friend_gap) + along * i64::from(line.spread) / RADIAN / 2
            } else {
                hundredths(ai.neutral_gap)
            };
            if beside.abs() > near || is_lying(world, f.who) {
                return None;
            }
            if f.at != line.from && !in_sight_across(defs, grids, line.from, f.at) {
                return None;
            }
            Some(if friend { Risk::Friend } else { Risk::Neutral })
        })
        .max()
        .unwrap_or(Risk::Clear)
}

/// The way from the middle of tile `from` to the middle of tile `to`, in the
/// tile space of `from`'s grid.
pub fn offset(grids: &Grids, from: Position, to: Position) -> Option<Point> {
    if grids.sector_of(from.grid) != grids.sector_of(to.grid) {
        return None;
    }
    let (x, y) = grids.middle_of(to)?;
    let (x, y) = grids.get(from.grid)?.transform.from_parent(x, y);
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    Some((x - middle(from.x), y - middle(from.y)))
}
