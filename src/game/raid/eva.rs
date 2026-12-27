//! Boarding in suits: the craft waits off the hull, and the raiders leave it
//! one by one through its airlock, push off for the way in and drift over.
//! The hull catches them as it does anyone
//! ([`crate::game::spacewalk::drift`]).
//!
//! They aim well and use no thrusters. Only somebody who missed, past the
//! nearest they came to the hull and still adrift, switches the suit's on and
//! steers back, for a lot of air.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{craft, crew, entry, Raid};
use crate::game::defs::Defs;
use crate::game::dock::PortRef;
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::medical::is_downed;
use crate::game::orders::give_next_tick;
use crate::game::pathfinding::find_path_across;
use crate::game::persist_index::by_id;
use crate::game::spacewalk::drift::Drifting;
use crate::game::spacewalk::push_off::launch;
use crate::game::trig::rotate;
use crate::game::visitors::at_most;
use crate::game::world::{Path, PlayerCommand, Position};

/// How far one drifts before the next pushes off, in 1/65536 tiles.
const APART: i64 = 3 * TILE / 2;

/// The next of them still in the craft goes to its airlock, or is there and
/// pushes off. Whether any are still in it.
pub(super) fn eject(world: &mut World, grids: &Grids, raid: &Raid) -> bool {
    let up = crew::up(world, raid);
    let next = up.into_iter().find(|&w| crew::is_in_craft(world, raid, w));
    let Some(who) = next else {
        return false;
    };
    let port = craft::port(raid.ship).position();
    let here = world.get::<Position>(who).copied();
    if here != Some(port) {
        walk_to(world, grids, who, craft::port(raid.ship));
        return true;
    }
    if !is_clear(world, grids, raid, port) {
        return true;
    }
    if let Some((dx, dy)) = way_over(world, grids, raid, who) {
        let speed = world.resource::<Defs>().spacewalk.push_off_speed;
        launch(world, grids, who, at_most((dx, dy), speed));
    }
    true
}

/// Whether the last to push off is far enough from `port` for the next.
fn is_clear(world: &World, grids: &Grids, raid: &Raid, port: Position) -> bool {
    let Some((x, y)) = middle(grids, port) else {
        return false;
    };
    let mut adrift = raid.crew.iter().filter_map(|&id| {
        let who = by_id(world, id)?;
        world.get::<Drifting>(who)
    });
    adrift.all(|b| (b.x - x).abs().max((b.y - y).abs()) >= APART)
}

/// `who` walks into the sealed airlock at `port`. No order and no search ends
/// in a shut one, so this goes to the tile inside it and a step on.
fn walk_to(world: &mut World, grids: &Grids, who: Entity, port: PortRef) {
    let ends = world.get::<Path>(who).and_then(|p| p.0.last().copied());
    let here = world.get::<Position>(who).copied();
    let Some(here) = here.filter(|_| ends != Some(port.position())) else {
        return;
    };
    let inside = entry::inner(&port);
    let way = find_path_across(grids, world.resource::<Defs>(), here, inside);
    if let (Some(mut way), Some(mut path)) = (way, world.get_mut::<Path>(who)) {
        way.push(port.position());
        path.0 = way;
    }
}

/// How far, and which way in the sector, `who` has yet to go to where they
/// are to take hold: each beside the last, by the raid's order.
fn way_over(world: &World, grids: &Grids, raid: &Raid, who: Entity) -> Option<(i64, i64)> {
    let way = raid.link.parent;
    let spots = entry::landings(world.resource::<Defs>(), grids, &way);
    let place = raid
        .crew
        .iter()
        .position(|&id| by_id(world, id) == Some(who));
    // Built over since: as near it as the hull lets them.
    let to = match spots.len() {
        0 => way.position(),
        n => spots[place? % n],
    };
    let from = match world.get::<Drifting>(who) {
        Some(body) => (body.x, body.y),
        None => middle(grids, *world.get::<Position>(who)?)?,
    };
    let to = middle(grids, to)?;
    Some((to.0 - from.0, to.1 - from.1))
}

/// The middle of the tile `at`, in its sector.
fn middle(grids: &Grids, at: Position) -> Option<(i64, i64)> {
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let transform = grids.get(at.grid)?.transform;
    Some(transform.to_parent(middle(at.x), middle(at.y)))
}

/// Whether any of them, still up, is adrift.
pub(super) fn any_adrift(world: &World, raid: &Raid) -> bool {
    let up = crew::up(world, raid);
    up.iter().any(|&who| world.get::<Drifting>(who).is_some())
}

/// Whoever drifted past the way in steers back to it. The drift system,
/// later this tick, does what they are told here.
pub(super) fn correct(world: &mut World, grids: &Grids, raid: &Raid) {
    for &id in &raid.crew {
        let who = by_id(world, id).filter(|&who| !is_downed(world, who));
        let Some(who) = who else { continue };
        if let Some(commands) = correction(world, grids, raid, who) {
            give_next_tick(world, who, commands);
        }
    }
}

/// What `who` does about where they are drifting; `None` while they are on
/// their way, or on course again.
fn correction(
    world: &World,
    grids: &Grids,
    raid: &Raid,
    who: Entity,
) -> Option<Vec<PlayerCommand>> {
    let body = world.get::<Drifting>(who)?;
    let hull = grids.get(raid.link.parent.grid)?;
    if hull.sector != body.sector {
        return None;
    }
    let way = way_over(world, grids, raid, who)?;
    // Their motion as the hull sees it.
    let (vx, vy) = (body.vx - hull.velocity.x, body.vy - hull.velocity.y);
    let nearing = i128::from(way.0) * i128::from(vx) + i128::from(way.1) * i128::from(vy);
    if !body.rcs_armed {
        return (nearing <= 0).then(|| vec![PlayerCommand::ToggleSuitRcs { on: true }]);
    }
    let def = world.resource::<Defs>().spacewalk;
    let want = at_most(way, def.push_off_speed);
    let off = (want.0 - vx, want.1 - vy);
    let (right, down) = rotate(off.0, off.1, body.heading_angle.wrapping_neg());
    // Less than half a burn off is as good as it gets.
    let sign = |v: i64| match v.abs() > def.rcs_impulse / 2 {
        true => v.signum() as i8,
        false => 0,
    };
    let (thrust, strafe) = (-sign(down), sign(right));
    let steer = PlayerCommand::SteerDrift {
        thrust,
        strafe,
        turn: 0,
    };
    ((thrust, strafe) != (0, 0)).then(|| vec![steer])
}

#[cfg(test)]
mod tests;
