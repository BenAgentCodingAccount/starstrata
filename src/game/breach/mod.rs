//! Breaking in through what is shut: a wall, a sealed airlock, a closed door
//! or a window (`docs/design/raids.md`). A breaching charge ([`charge`]) blows
//! a hole in it, loudly; a plasma cutter ([`cut`]) takes far longer and is
//! barely heard. Raiders, crew who are told to and the possessed all use the
//! same two things in the same way ([`order`]).
//!
//! What is left is a hole like any other: whatever breaking the tile leaves
//! ([`crate::game::structure_damage`]). Air going out through it, crew mending
//! it and all else that follows is nothing of this module's.

pub mod charge;
pub mod cut;
pub(crate) mod order;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::allegiance_of;
use crate::game::attack::Attack;
use crate::game::defs::{Defs, RoomPart, Sound};
use crate::game::equipment::carried::{self, carried};
use crate::game::grid::Grids;
use crate::game::guns::ammo;
use crate::game::heading::Heading;
use crate::game::people::people;
use crate::game::sound::hears;
use crate::game::structure_damage::damage_against;
use crate::game::workplace::level_of;
use crate::game::world::{Item, Position};

pub use charge::{breach_system, ArmedCharge};

/// What someone breaks in with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Charge(Entity),
    Cutter(Entity),
}

/// Whether something that can be broken through shuts the way at `at`.
pub fn is_shut(defs: &Defs, grids: &Grids, at: Position) -> bool {
    level_of(grids, at).is_some_and(|level| {
        let map = &level.tile_map;
        let bound = |kind| defs.tile(kind).room == RoomPart::Bound;
        map.tile(at.x, at.y).is_some_and(bound)
            && map.is_blocked(at.x, at.y)
            && defs.toughness_at(map, at.x, at.y).is_some()
    })
}

/// Whether `attack` does the tile at `at` any harm.
fn harms(defs: &Defs, grids: &Grids, at: Position, attack: &Attack) -> bool {
    let map = level_of(grids, at).map(|l| &l.tile_map);
    let toughness = map.and_then(|m| defs.toughness_at(m, at.x, at.y));
    toughness.is_some_and(|t| damage_against(&t, attack) > 0)
}

/// Whether `item` is something to break in with.
pub fn is_tool(world: &World, item: Entity) -> bool {
    charge::def_of(world, item).is_some() || cut::is_cutter(world, item)
}

/// What `who` would break through the tile at `at` with: what is in their
/// hand, else a charge, else a cutter with a shot in it or to put in it.
pub fn tool_for(world: &World, grids: &Grids, who: Entity, at: Position) -> Option<Tool> {
    let defs = world.resource::<Defs>();
    let as_tool = |item: Entity| {
        if let Some(def) = charge::def_of(world, item) {
            return harms(defs, grids, at, &charge::breach(def)).then_some(Tool::Charge(item));
        }
        let gun = ammo::gun_def(world, item).filter(|g| g.cutter)?;
        let cuts = harms(defs, grids, at, &gun.shot.attack());
        (cuts && ammo::has_ammo_for(world, who, item)).then_some(Tool::Cutter(item))
    };
    let held = carried::active_stack(world, who).and_then(as_tool);
    held.or_else(|| {
        let all: Vec<Tool> = (carried(world, who).into_iter())
            .filter_map(|c| as_tool(c.item))
            .collect();
        let charge = all.iter().find(|t| matches!(t, Tool::Charge(_)));
        charge.or(all.first()).copied()
    })
}

/// The way from `from` to `to` right beside it, across a dock too, in the
/// frame of `from`.
pub(crate) fn way_to(grids: &Grids, from: Position, to: Position) -> Option<(i8, i8)> {
    let ways = Heading::ALL.into_iter().map(|h| h.offset());
    let mut there = ways.filter(|&way| grids.docks.neighbour(from, way) == Some(to));
    there.next()
}

/// `who` is breaking in at `at`, with `sound`: the player is told once
/// somebody of theirs can hear it, unless it is one of theirs who does it.
fn heard(world: &mut World, grids: &Grids, who: Entity, sound: Sound, at: Position) {
    if allegiance_of(world, who).is_player() {
        return;
    }
    let ours = |e: Entity| allegiance_of(world, e).is_player();
    let mut listening = people(world).map(|e| e.id()).filter(|&e| ours(e));
    let heard = listening.any(|e| hears(world, grids, sound, at, e));
    drop(listening);
    if heard {
        crate::game::activity::other::breaking_in(world, at, sound);
    }
}

/// The item kind of `item`.
fn kind_of(world: &World, item: Entity) -> u16 {
    world.get::<Item>(item).map_or(0, |i| i.item_type_id)
}

#[cfg(test)]
mod tests;
