//! Planning many blueprints at once, as the free camera's build mode does:
//! a straight line of one build, taking down the top layer of everything
//! in a rectangle, and cancelling every blueprint and site in one.
//!
//! Walls dragged at a slant are in `slope.rs`.
//!
//! Lines and rectangles are on one level of one grid: the start's.

mod slope;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{can_be_done, cancel_blueprint, planned, planned_for, Blueprint};
use crate::game::construction::ConstructionSite;
use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::facing::{can_face, planned_facing};
use crate::game::fast_hash::FastSet;
use crate::game::front::would_be_blocked;
use crate::game::grid::Grids;
use crate::game::objects::{covered_tiles, site_options_at};
use crate::game::read;
use crate::game::world::{Heading, PersistId, Position, TileKind};

/// The tiles of a straight line from `start` towards `end`, snapped to a
/// row or a column: a row when it goes at least as far across as down,
/// else a column. `[start]` when they are one tile.
pub fn line_tiles(start: Position, end: Position) -> Vec<Position> {
    let (dx, dy) = (
        i32::from(end.x) - i32::from(start.x),
        i32::from(end.y) - i32::from(start.y),
    );
    let (step, n) = if dx.abs() >= dy.abs() {
        ((dx.signum(), 0), dx.abs())
    } else {
        ((0, dy.signum()), dy.abs())
    };
    (0..=n)
        .map(|i| {
            let x = i32::from(start.x) + step.0 * i;
            let y = i32::from(start.y) + step.1 * i;
            start.with_xy(x as u16, y as u16)
        })
        .collect()
}

/// The tiles of a line of `action` from `start` towards `end`, each with
/// what is to go there: walls and windows go at a slant too ([`slope`]), all
/// else, and what has a shape already, along a row or a column.
pub fn line_of(
    defs: &Defs,
    start: Position,
    end: Position,
    action: SiteAction,
) -> Vec<(Position, SiteAction)> {
    match action.takes_shape(defs) && action.shape().is_none() {
        true => slope::sloped(defs, start, end, action),
        false => {
            let tiles = line_tiles(start, end).into_iter();
            tiles.map(|at| (at, action)).collect()
        }
    }
}

/// The tiles of the rectangle with corners `a` and `b`, row by row.
pub fn rect_tiles(a: Position, b: Position) -> Vec<Position> {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    (y0..=y1)
        .flat_map(|y| (x0..=x1).map(move |x| a.with_xy(x, y)))
        .collect()
}

/// The action to plan for `wanted` at `at`, if one can be planned there
/// (a free tile where it can be done). A fixture hangs on the first side
/// of the wall, north, east, south, west, it can hang on: `wanted`'s side
/// is not looked at.
pub fn resolve(
    world: &World,
    grids: &Grids,
    at: Position,
    wanted: SiteAction,
) -> Option<SiteAction> {
    if planned_for(world, at, wanted) {
        return None;
    }
    let candidates: Vec<SiteAction> = match wanted {
        SiteAction::Mount { kind, .. } => Heading::ALL
            .into_iter()
            .map(|side| SiteAction::Mount { kind, side })
            .collect(),
        other => vec![other],
    };
    candidates
        .into_iter()
        .find(|&action| can_be_done(world, grids, at, action))
}

/// What planning something on a tile would come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub at: Position,
    /// What was asked for.
    pub wanted: SiteAction,
    /// What would be planned; `None` where it can't be.
    pub action: Option<SiteAction>,
    /// The way it would face, if it has a front.
    pub facing: Option<Heading>,
    /// Whether it can stand facing that way.
    pub stands: bool,
    /// Whether the front it is used from would be blocked
    /// ([`crate::game::front`]): it can be built, but not used.
    pub front_blocked: bool,
}

impl Plan {
    /// Whether it can be planned there, the way it is turned.
    pub fn can_be_built(&self) -> bool {
        self.action.is_some() && self.stands
    }
}

/// What planning `wanted` at `at` would come to, `turned` that way or as
/// it sits by itself ([`crate::game::facing`]).
pub fn plan(
    world: &World,
    grids: &Grids,
    at: Position,
    wanted: SiteAction,
    turned: Option<Heading>,
) -> Plan {
    let defs = world.resource::<Defs>();
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    let map = level.map(|l| &l.tile_map);
    let facing = map.and_then(|m| planned_facing(defs, m, at.xy(), wanted, turned));
    let stands = map
        .zip(facing)
        .is_none_or(|(m, facing)| can_face(defs, m, at.xy(), wanted, facing));
    Plan {
        at,
        wanted,
        action: resolve(world, grids, at, wanted),
        facing,
        stands,
        front_blocked: level.is_some_and(|l| would_be_blocked(defs, l, at.xy(), wanted, facing)),
    }
}

/// The layers a mass deconstruct takes down, bottom first: one at a time,
/// the highest there is in the rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Bare subfloor, and what is laid on it (cables).
    Subfloor,
    /// Floor plating.
    Floor,
    /// Everything standing on a tile: walls, windows, doors, airlocks,
    /// machines, furniture, objects (and the wall fixtures that come down
    /// with their wall).
    Top,
}

/// The layer on top at `at`; `None` where there is nothing to take down
/// (ground, space, an open hole). An object stands on the tile if it is
/// among `covered` ([`covered_tiles`]).
fn layer_at(grids: &Grids, covered: &FastSet<Position>, at: Position) -> Option<Layer> {
    if covered.contains(&at) {
        return Some(Layer::Top);
    }
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    match map.tile(at.x, at.y)? {
        TileKind::Ground | TileKind::Space | TileKind::Open => None,
        TileKind::Subfloor => Some(Layer::Subfloor),
        TileKind::Floor => Some(Layer::Floor),
        _ => Some(Layer::Top),
    }
}

/// What a mass deconstruct over the rectangle `a`..`b` plans: on each tile
/// whose top is the rectangle's highest layer, taking it down (on bare
/// subfloor, what is laid there first). Tiles already planned are left.
pub fn deconstruct_plan(
    world: &World,
    grids: &Grids,
    a: Position,
    b: Position,
) -> Vec<(Position, SiteAction)> {
    let tiles = rect_tiles(a, b);
    let covered = covered_tiles(world);
    let layers = tiles.iter().map(|&at| layer_at(grids, &covered, at));
    let layers: Vec<Option<Layer>> = layers.collect();
    let Some(top) = layers.iter().flatten().max().copied() else {
        return Vec::new();
    };
    tiles
        .into_iter()
        .zip(layers)
        .filter(|&(_, layer)| layer == Some(top))
        .filter_map(|(at, _)| Some((at, takes_down(world, grids, at)?)))
        .collect()
}

/// Taking down the top of `at`: what is laid on bare subfloor first, else
/// the top layer. `None` when it can't be planned there.
fn takes_down(world: &World, grids: &Grids, at: Position) -> Option<SiteAction> {
    if planned(world, at) {
        return None;
    }
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    let options = site_options_at(world, map, at);
    let take_up = options
        .iter()
        .copied()
        .find(|o| matches!(o, SiteAction::TakeUp(_)));
    take_up.or_else(|| {
        options
            .contains(&SiteAction::Deconstruct)
            .then_some(SiteAction::Deconstruct)
    })
}

/// The blueprints in the rectangle `a`..`b`, in `PersistId` order.
pub fn blueprints_in(world: &World, a: Position, b: Position) -> Vec<(Entity, Position)> {
    with_in::<Blueprint>(world, a, b)
}

/// The construction sites (builds, mounts, repairs, taking down) in the
/// rectangle `a`..`b`, in `PersistId` order.
pub fn sites_in(world: &World, a: Position, b: Position) -> Vec<(Entity, Position)> {
    with_in::<ConstructionSite>(world, a, b)
}

/// The entities with a `C` in the rectangle `a`..`b` (on `a`'s grid and
/// level), in `PersistId` order.
fn with_in<C: bevy_ecs::component::Component>(
    world: &World,
    a: Position,
    b: Position,
) -> Vec<(Entity, Position)> {
    let inside = |p: &Position| {
        (p.grid, p.z) == (a.grid, a.z)
            && (a.x.min(b.x)..=a.x.max(b.x)).contains(&p.x)
            && (a.y.min(b.y)..=a.y.max(b.y)).contains(&p.y)
    };
    let mut found: Vec<(u64, Entity, Position)> = read::with::<C>(world)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
        .filter(|(_, _, p)| inside(p))
        .collect();
    found.sort_unstable_by_key(|&(id, ..)| id);
    found.into_iter().map(|(_, e, p)| (e, p)).collect()
}

/// Cancel every blueprint and construction site in the rectangle `a`..`b`.
/// A blueprint frees what was set aside for it where it lies
/// ([`cancel_blueprint`]); a site gives back what placing it cost, put
/// down on its tile, or beside it where that blocks (a wall being taken
/// down), as a broken tile's site does. Whoever worked on a site stops on
/// their next tick. Returns how many were cancelled.
pub fn cancel_in(world: &mut World, grids: &Grids, a: Position, b: Position) -> usize {
    let blueprints = blueprints_in(world, a, b);
    for &(bp, _) in &blueprints {
        cancel_blueprint(world, bp);
    }
    let sites = sites_in(world, a, b);
    for &(_, at) in &sites {
        let (cost, fitted) = crate::game::systems::clear_site(world, at);
        if let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) {
            crate::game::systems::put_down_near(world, &level.tile_map, at, cost);
            crate::game::crafting::parts::put_near_on(world, &level.tile_map, at, fitted);
        }
    }
    blueprints.len() + sites.len()
}

#[cfg(test)]
mod tests;
