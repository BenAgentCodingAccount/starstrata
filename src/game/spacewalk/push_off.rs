//! Letting go of a hull: a push from where one holds on into open space.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::catching::motion;
use super::drift::Drifting;
use super::{covered_tile, holds, is_outside, is_suited};
use crate::game::defs::Defs;
use crate::game::grid::{Grid, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::medical::{Body, Lying, Treating};
use crate::game::pull::Pulling;
use crate::game::trig::rotate;
use crate::game::world::{Path, Piloting, Position, TileKind, WorkingOn};

/// The fastest a hull throws whoever lets go of it, in 1/65536 tiles a
/// tick. More than this is no motion but a jump, as docking makes.
const MOST_THROW: i64 = 4 * TILE;

/// Whether `here` is a hold to push off from towards `(dx, dy)` (each -1, 0
/// or 1): open space is there, on the map or off its edge.
pub fn can_push_off(grids: &Grids, defs: &Defs, here: Position, (dx, dy): (i8, i8)) -> bool {
    let under_way = grids.sector_of(here.grid).is_under_way();
    if (dx, dy) == (0, 0) || under_way || !is_outside(grids, here) {
        return false;
    }
    let Some(level) = grids.get(here.grid).and_then(|g| g.level(here.z)) else {
        return false;
    };
    let map = &level.tile_map;
    let (x, y) = (
        i64::from(here.x) + i64::from(dx.signum()),
        i64::from(here.y) + i64::from(dy.signum()),
    );
    let on_map = u16::try_from(x).ok().zip(u16::try_from(y).ok());
    let empty = on_map.is_none_or(|(x, y)| {
        map.tile(x, y).is_none_or(|k| k == TileKind::Space) && !level.blocked_by_object(x, y)
    });
    holds(defs, map, here.x, here.y)
        && empty
        && !covered_tile(grids, defs, here.grid, here.z, (x, y))
}

/// `who` pushes off towards `(dx, dy)` of their grid. They keep the motion
/// the hull had under them. Returns whether they did
/// ([`can_push_off`]).
pub(super) fn push_off(world: &mut World, grids: &Grids, who: Entity, way: (i8, i8)) -> bool {
    let Some(here) = world.get::<Position>(who).copied() else {
        return false;
    };
    let defs = world.resource::<Defs>();
    let Some(grid) = grids.get(here.grid) else {
        return false;
    };
    if !can_push_off(grids, defs, here, way) {
        return false;
    }
    let (px, py) = both_ways(way.0, way.1, defs.spacewalk.push_off_speed);
    let push = rotate(px, py, grid.transform.angle);
    launch(world, grids, who, push)
}

/// `who` lets go of the grid they are on, from the middle of their tile,
/// with a push of `(px, py)` in the sector, in 1/65536 tiles a tick, on top
/// of the motion the hull has there. Returns whether they are on one.
pub(crate) fn launch(world: &mut World, grids: &Grids, who: Entity, (px, py): (i64, i64)) -> bool {
    let Some(here) = world.get::<Position>(who).copied() else {
        return false;
    };
    let Some(grid) = grids.get(here.grid) else {
        return false;
    };
    let def = world.resource::<Defs>().spacewalk;
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let middle = (middle(here.x), middle(here.y));
    let (x, y) = grid.transform.to_parent(middle.0, middle.1);
    let (vx, vy) = carried(grid, middle);
    // Up stays the up they had, which is their dock tree's.
    let up = grids.get(grids.docks.root(here.grid)).unwrap_or(grid);
    let up = up.transform.angle;
    let turns = grids.docks.turns_to_root(here.grid);
    let body = Drifting {
        sector: grid.sector,
        x,
        y,
        vx: vx + px,
        vy: vy + py,
        z: grid.transform.level.saturating_add(here.z),
        heading_angle: up,
        ang_vel: 0,
        camera_angle: up,
        rcs_armed: false,
        left_grid: Some((here.grid, def.regrab_cooldown_ticks)),
        left_cleared: false,
        ejected: false,
    };
    if let Some(mut path) = world.get_mut::<Path>(who) {
        // Emptied, not removed: crew without one never walk again.
        path.0.clear();
    }
    if let Some(mut facing) = world.get_mut::<crate::game::heading::Heading>(who) {
        *facing = facing.turned(turns);
    }
    // A sealed suit opens its tank by itself out there.
    if is_suited(world, who) {
        if let Some(mut body) = world.get_mut::<Body>(who) {
            body.internals = true;
        }
    }
    world
        .entity_mut(who)
        .remove::<(Position, WorkingOn, Piloting, Pulling, Treating, Lying)>()
        .insert(body);
    true
}

/// `who`, in a chute at their place, is shot out of it by `push` of its
/// grid: they drift from the tile beyond it.
pub(crate) fn eject(world: &mut World, grids: &Grids, who: Entity, push: (i64, i64)) {
    let Some(grid) = world
        .get::<Position>(who)
        .and_then(|here| grids.get(here.grid))
    else {
        return;
    };
    let angle = grid.transform.angle;
    let one = |v: i64| v.signum() * TILE;
    let (ox, oy) = rotate(one(push.0), one(push.1), angle);
    launch(world, grids, who, rotate(push.0, push.1, angle));
    if let Some(mut body) = world.get_mut::<Drifting>(who) {
        (body.x, body.y) = (body.x + ox, body.y + oy);
        body.ejected = true;
    }
}

/// How the point `at` of `grid` (its own tile space) moves, in the sector.
/// Its own motion, not `Grid::velocity`: a docked ship has none of that, and
/// the far end of a turning one moves faster.
pub(super) fn carried(grid: &Grid, at: (i64, i64)) -> (i64, i64) {
    let (vx, vy) = motion(grid, at);
    match vx.abs().max(vy.abs()) > MOST_THROW {
        true => (grid.velocity.x, grid.velocity.y),
        false => (vx, vy),
    }
}

/// `speed` along `(dx, dy)`, by their signs: no faster both ways at once.
pub(super) fn both_ways(dx: i8, dy: i8, speed: i64) -> (i64, i64) {
    let speed = match dx != 0 && dy != 0 {
        true => speed * 181 / 256,
        false => speed,
    };
    (
        i64::from(dx.signum()) * speed,
        i64::from(dy.signum()) * speed,
    )
}
