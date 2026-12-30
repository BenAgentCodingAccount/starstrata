//! Breaking in as ordered ([`PawnOrder::Breach`]): get beside it, then plant
//! a charge and wait, or cut until it gives. Raiders are given the same order
//! ([`crate::game::raid`]), and give it themselves where a sealed airlock of
//! the player's is in their way ([`force`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{charge, is_shut, tool_for, way_to, Tool};
use crate::game::defs::Defs;
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::{ammo, Stance};
use crate::game::heading::Heading;
use crate::game::jobs::arms::in_hand;
use crate::game::orders::give_next_tick;
use crate::game::pawn_orders::{can_stand, shortest_path, OrderQueue, PawnOrder};
use crate::game::spacewalk;
use crate::game::spacing::is_taken;
use crate::game::world::{Path, PersistId, Piloting, PlayerCommand, Position, WorkingOn};

/// Whether `who` has what it takes to break through the tile at `at`.
pub(crate) fn can(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    is_shut(world.resource::<Defs>(), grids, at)
        && (charge::on(world, at).is_some() || tool_for(world, grids, who, at).is_some())
}

/// A tick of `who` breaking through the tile at `at`. False once it is over:
/// it is open, or they have nothing to do it with, or can't get to it.
pub(crate) fn step(world: &mut World, grids: &Grids, who: Entity, at: Position) -> bool {
    if !can(world, grids, who, at) {
        return false;
    }
    let Some(&here) = world.get::<Position>(who) else {
        return false;
    };
    // One is on it already: well clear of it is anywhere on this side.
    if charge::on(world, at).is_some() {
        stand_still(world, who);
        return true;
    }
    let Some(way) = way_to(grids, here, at) else {
        return walk(world, grids, who, here, at);
    };
    stand_still(world, who);
    match tool_for(world, grids, who, at) {
        Some(Tool::Charge(_)) => give_next_tick(world, who, [PlayerCommand::PlantCharge { at }]),
        Some(Tool::Cutter(cutter)) => {
            in_hand(world, who, cutter);
            let id = world.get::<PersistId>(cutter).map(|p| p.0);
            let stance = world.get::<Stance>(who).copied();
            let ready = stance.is_some_and(|s| Some(s.gun) == id && s.wait == 0);
            if !ready {
            } else if ammo::can_shoot(world, cutter) {
                let aim = |v: u16, d: i8| (i64::from(v) + i64::from(d)) * TILE + TILE / 2;
                let (x, y) = (aim(here.x, way.0), aim(here.y, way.1));
                give_next_tick(world, who, [PlayerCommand::Fire { x, y }]);
            } else {
                give_next_tick(world, who, [PlayerCommand::Reload]);
            }
        }
        None => return false,
    }
    true
}

fn stand_still(world: &mut World, who: Entity) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0.clear();
    }
}

/// Walk on to a place beside `at`, or set out for one.
fn walk(world: &mut World, grids: &Grids, who: Entity, here: Position, at: Position) -> bool {
    let defs = world.resource::<Defs>();
    let out = spacewalk::is_suited(world, who);
    let beside = Heading::ALL
        .into_iter()
        .filter_map(|h| grids.docks.neighbour(at, h.offset()));
    let stands: Vec<Position> = beside
        .filter(|&p| {
            // A dock's own port is shut until they go through it.
            let port = grids.docks.link_at(p).is_some() && !is_barred(world, grids, who, p);
            can_stand(defs, grids, p) || port || (out && spacewalk::can_stay(grids, defs, p))
        })
        .filter(|&p| !is_taken(world, who, p))
        .collect();
    let ends = world.get::<Path>(who).and_then(|p| p.0.last());
    if ends.is_some_and(|end| stands.contains(end)) {
        return true;
    }
    let Some(way) = shortest_path(defs, grids, here, stands.into_iter(), out) else {
        return false;
    };
    let mut person = world.entity_mut(who);
    person.remove::<(WorkingOn, Piloting)>().insert(Path(way));
    true
}

/// Whether the sealed airlock at `at` is one `who` has to break through.
fn is_barred(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let side = crate::game::allegiance::allegiance_of(world, who);
    crate::game::airlock::bars(grids, at, side)
}

/// Whether the airlock at `at` is where a ship is docked, and neither end is
/// of `who`'s side.
fn holds_a_ship(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let side = crate::game::allegiance::allegiance_of(world, who);
    let theirs = |id| grids.get(id).is_some_and(|g| g.owner == side);
    let link = grids.docks.link_at(at);
    link.is_some_and(|l| !theirs(l.parent.grid) && !theirs(l.child.grid))
}

/// `who` walks up to the sealed airlock at `at`, which nobody opens for them:
/// they break through it before they go on, or give up what they were at, as
/// they do where breaking it would only cast loose the ship behind it.
pub(crate) fn force(world: &mut World, grids: &Grids, who: Entity, at: Position) {
    stand_still(world, who);
    if !can(world, grids, who, at) || holds_a_ship(world, grids, who, at) {
        world.entity_mut(who).remove::<OrderQueue>();
        return;
    }
    let mut person = world.entity_mut(who);
    let mut queue = person.take::<OrderQueue>().unwrap_or_default();
    queue.acted = false;
    queue.orders.push_front(PawnOrder::Breach { at });
    person.insert(queue);
}
