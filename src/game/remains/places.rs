//! Where the dead are taken: the nearest morgue tray, incinerator or chute
//! with room, where one of the crew's own is prepared, the floor beside full
//! drawers, and where someone in a suit can throw things out by hand.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::holder::{self, dead_at, Kind};
use super::{def, remains, Deed};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::medical::lying_on;
use crate::game::pathfinding::{find_nearest_across, find_nearest_out, MAX_SEARCH_NODES};
use crate::game::pawn_orders::{can_stand, steps_to, OrderQueue, PawnOrder};
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::spacewalk;
use crate::game::workplace::level_of;
use crate::game::world::{PersistId, Position, TileKind};

/// How many of the nearest machines, as the crow flies, a way is looked for
/// to.
const TRIES: usize = 4;

/// The tiles a free floor tile has round it at least, of eight, that people
/// can walk on, so a body on it leaves a way past.
const ROOM_ROUND: usize = 5;

/// What takes a body for `deed`.
pub fn kind_for(deed: Deed) -> Option<Kind> {
    match deed {
        Deed::Morgue => Some(Kind::Drawers),
        Deed::Burn { .. } => Some(Kind::Incinerator),
        Deed::Space { .. } => Some(Kind::Chute),
        Deed::Move(_) | Deed::Strip => None,
    }
}

/// Every one of `kind` on the player's grids, and the tile in front of it.
pub fn units(grids: &Grids, kind: Kind) -> Vec<(Position, Position)> {
    let mut found = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) == Some(kind.tile()) {
                        let at = Position::new(grid.id, x, y, z);
                        found.extend(holder::front(grids, at).map(|(_, front)| (at, front)));
                    }
                }
            }
        }
    }
    found
}

/// The bodies someone sees to now, on a job or on orders, by `PersistId`.
pub fn seen_to(world: &World) -> Vec<u64> {
    let jobs = read::with::<JobAssignment>(world).filter_map(|(_, a)| match a.job {
        JobKind::Body { body, .. } | JobKind::TakeOff { body, .. } => Some(body),
        _ => None,
    });
    let orders = read::with::<OrderQueue>(world).filter_map(|(_, q)| match q.orders.front()? {
        PawnOrder::Body { body, .. } => Some(*body),
        _ => None,
    });
    let mut all: Vec<u64> = jobs.chain(orders).collect();
    all.sort_unstable();
    all
}

/// Whether the one of `kind` at `unit` takes the body `id` now, with those
/// on their way to it already.
pub fn takes(world: &World, grids: &Grids, kind: Kind, unit: Position, id: u64) -> bool {
    let coming = seen_to(world).into_iter().filter(|&other| {
        let to = by_id(world, other).and_then(|b| remains(world, b).to);
        other != id && to == Some(unit)
    });
    let is_it = holder::front(grids, unit).is_some_and(|(k, _)| k == kind);
    is_it
        && holder::room(world, kind, unit) > coming.count()
        && (kind == Kind::Drawers || holder::can_run(grids, kind, unit).is_ok())
}

/// The nearest one of `kind` that takes the body `id` lying at `from`, by
/// steps.
pub fn nearest(
    world: &World,
    grids: &Grids,
    kind: Kind,
    from: Position,
    id: u64,
) -> Option<Position> {
    let mut all = units(grids, kind);
    all.retain(|&(unit, _)| takes(world, grids, kind, unit, id));
    nearest_front(world, grids, all, from).map(|(unit, _)| unit)
}

fn nearest_front(
    world: &World,
    grids: &Grids,
    mut all: Vec<(Position, Position)>,
    from: Position,
) -> Option<(Position, Position)> {
    let off = |p: Position| {
        let level = (p.grid != from.grid, p.z.abs_diff(from.z));
        (level, p.x.abs_diff(from.x) + p.y.abs_diff(from.y))
    };
    all.sort_by_key(|&(unit, _)| (off(unit), unit.grid, unit.z, unit.y, unit.x));
    all.truncate(TRIES);
    let defs = world.resource::<Defs>();
    let out = spacewalk::is_outside(grids, from);
    let far = |&(_, front): &(Position, Position)| steps_to(defs, grids, from, front, out);
    let near = all.into_iter().filter_map(|u| Some((far(&u)?, u)));
    // Of equals the first, as they are sorted.
    near.min_by_key(|&(steps, _)| steps).map(|(_, u)| u)
}

/// The tiles one can walk to from `from` that are no further off than crew
/// go to prepare someone, the nearest first.
fn around(world: &World, grids: &Grids, from: Position) -> Vec<Position> {
    let most = def(world).prepare_within;
    let near = |p: Position| is_within(p, from, most);
    let mut found = Vec::new();
    let nodes = usize::from(most) * usize::from(most) * 4;
    let _ = find_nearest_across(grids, world.resource(), from, nodes, |p| {
        if near(p) {
            found.push(p);
        }
        false
    });
    found
}

fn is_within(p: Position, of: Position, most: u16) -> bool {
    (p.grid, p.z) == (of.grid, of.z) && p.x.abs_diff(of.x) + p.y.abs_diff(of.y) <= most
}

fn tile(grids: &Grids, at: Position) -> Option<TileKind> {
    level_of(grids, at)?.tile_map.tile(at.x, at.y)
}

/// Whether a table there is one people sit down at to eat or play.
fn is_public(grids: &Grids, at: Position) -> bool {
    const REACH: u16 = 5;
    let (xs, ys) = (
        at.x.saturating_sub(REACH)..=at.x + REACH,
        at.y.saturating_sub(REACH)..=at.y + REACH,
    );
    ys.flat_map(|y| xs.clone().map(move |x| at.with_xy(x, y)))
        .any(|p| {
            matches!(
                tile(grids, p),
                Some(TileKind::Stove | TileKind::CardTable | TileKind::Arcade)
            )
        })
}

/// Whether a body can lie on the floor at `at` out of everyone's way.
fn is_spare_floor(world: &World, grids: &Grids, at: Position, fronts: &[Position]) -> bool {
    let defs = world.resource::<Defs>();
    let bare = matches!(tile(grids, at), Some(TileKind::Floor | TileKind::Ground));
    if !bare || fronts.contains(&at) || !dead_at(world, at).is_empty() {
        return false;
    }
    let round = (-1..=1i32).flat_map(|dy| (-1..=1i32).map(move |dx| (dx, dy)));
    let open = round.filter(|&(dx, dy)| {
        let (x, y) = (i32::from(at.x) + dx, i32::from(at.y) + dy);
        let xy = u16::try_from(x).ok().zip(u16::try_from(y).ok());
        let stands = |(x, y)| can_stand(defs, grids, at.with_xy(x, y));
        (dx, dy) != (0, 0) && xy.is_some_and(stands)
    });
    open.count() >= ROOM_ROUND
}

/// Where `body` is prepared for the drawer whose front is `front`: the best
/// place near it, a morgue slab, an operating table, a table nobody eats
/// at, else the floor.
pub fn prepare_at(world: &World, grids: &Grids, front: Position, body: Entity) -> Option<Position> {
    let near = around(world, grids, front);
    let free = |at: Position| {
        lying_on(world, at).is_none_or(|e| e == body)
            && dead_at(world, at).iter().all(|&e| e == body)
    };
    let on = |kind: TileKind| {
        let mut all = near.iter().copied();
        let fits = |&at: &Position| {
            tile(grids, at) == Some(kind)
                && free(at)
                && (kind != TileKind::Table || !is_public(grids, at))
        };
        all.find(fits)
    };
    let floor = || {
        let floor = |at: Position| is_spare_floor(world, grids, at, &[front]);
        near.iter().copied().find(|&at| floor(at))
    };
    on(TileKind::MorgueSlab)
        .or_else(|| on(TileKind::OperatingTable))
        .or_else(|| on(TileKind::Table))
        .or_else(floor)
}

/// The floor beside the nearest morgue trays, full as they are, for a body
/// at `from`.
pub fn beside_drawers(world: &World, grids: &Grids, from: Position) -> Option<Position> {
    let all = units(grids, Kind::Drawers);
    let fronts: Vec<Position> = all.iter().map(|&(_, front)| front).collect();
    let (_, front) = nearest_front(world, grids, all, from)?;
    let near = around(world, grids, front);
    let mut near = near.into_iter();
    near.find(|&at| is_spare_floor(world, grids, at, &fronts))
}

/// Whether `at` is about where bodies wait for a drawer.
pub fn is_beside_drawers(world: &World, drawers: &[(Position, Position)], at: Position) -> bool {
    let most = def(world).prepare_within;
    drawers.iter().any(|&(_, front)| is_within(at, front, most))
}

/// The way things thrown from `at` leave: into space beside it with nothing
/// in the way.
pub fn way_off(grids: &Grids, defs: &Defs, at: Position) -> Option<Heading> {
    Heading::ALL
        .into_iter()
        .find(|&way| spacewalk::is_clear(grids, defs, at, way))
}

/// The nearest place to `from` where someone in a suit can throw things
/// into space.
pub fn ledge(world: &World, grids: &Grids, from: Position) -> Option<Position> {
    let defs = world.resource::<Defs>();
    let good = |p: Position| way_off(grids, defs, p).is_some();
    let way = find_nearest_out(grids, defs, from, MAX_SEARCH_NODES, good)?;
    Some(way.last().copied().unwrap_or(from))
}

/// Whether a drawer slid out by hand lays `body`, at `at`, before it.
pub fn is_laid_out(world: &World, drawers: &[(Position, Position)], at: Position) -> bool {
    let out = |unit| holder::holder(world, Kind::Drawers, unit).open.is_some();
    drawers
        .iter()
        .any(|&(unit, front)| front == at && out(unit))
}

/// The `PersistId` of `body`.
pub(super) fn id_of(world: &World, body: Entity) -> u64 {
    world.get::<PersistId>(body).map_or(0, |p| p.0)
}
