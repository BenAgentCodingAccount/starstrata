//! A faction's people closing in: on the nearest enemy they can reach a
//! way to, else on the nearest power source (a decoration that puts out
//! power) of a grid whose side is hostile to theirs. They walk; they open
//! doors as anyone does, and don't yet break through walls.

use bevy_ecs::world::World;

use super::foes::Fighter;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::pawn_orders::path_to;
use crate::game::read::with;
use crate::game::routine::REPLAN_DELAY_TICKS;
use crate::game::schedule::TickCount;
use crate::game::world::{Decoration, Path, Position};

/// `me` heads for the nearest of their enemies among `fighters`, else the
/// nearest hostile power source: planned again every
/// [`REPLAN_DELAY_TICKS`] ticks (one tick of them picked by their
/// `PersistId`), since the enemy moves.
pub fn advance(world: &mut World, grids: &Grids, fighters: &[Fighter], me: &Fighter) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !(tick + me.id).is_multiple_of(u64::from(REPLAN_DELAY_TICKS)) {
        return;
    }
    let Some(goal) = goal(world, grids, fighters, me) else {
        return;
    };
    let way = path_to(world.resource::<Defs>(), grids, me.at, goal, false);
    if let Some(mut path) = world.get_mut::<Path>(me.who) {
        path.0 = way.unwrap_or_default();
    }
}

/// Where `me` heads: the nearest enemy, else the nearest hostile power.
/// Distances are in the dock tree's frame; only places in `me`'s tree.
fn goal(world: &World, grids: &Grids, fighters: &[Fighter], me: &Fighter) -> Option<Position> {
    let docks = &grids.docks;
    let root = docks.root(me.at.grid);
    let near = |p: Position| {
        let (ax, ay) = docks.to_root_tile(me.at.grid, i32::from(me.at.x), i32::from(me.at.y));
        let (bx, by) = docks.to_root_tile(p.grid, i32::from(p.x), i32::from(p.y));
        (
            i64::from(ax - bx).abs() + i64::from(ay - by).abs(),
            i32::from(me.at.z - p.z).abs(),
        )
    };
    let reachable = |p: &Position| docks.root(p.grid) == root;
    let enemy = fighters
        .iter()
        .filter(|f| me.side.is_hostile_to(f.side) && reachable(&f.at))
        .min_by_key(|f| (near(f.at), f.id))
        .map(|f| f.at);
    if enemy.is_some() {
        return enemy;
    }
    let defs = world.resource::<Defs>();
    let mut power: Vec<Position> = with::<Decoration>(world)
        .filter(|(_, d)| defs.decoration(d.kind).is_some_and(|d| d.power_output > 0))
        .filter_map(|(e, _)| e.get::<Position>().copied())
        .filter(reachable)
        .filter(|p| {
            grids
                .get(p.grid)
                .is_some_and(|g| me.side.is_hostile_to(g.owner))
        })
        .collect();
    power.sort_by_key(|&p| (near(p), p.grid.0, p.z, p.y, p.x));
    power.first().copied()
}
