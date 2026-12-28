//! What becomes of the dead (docs/design/bodies.md): morgue drawers, the
//! incinerator and the ejection chute ([`holder`]), what is thrown into
//! space flying off beneath everything ([`flung`]), where a body is taken
//! ([`places`]) and seeing to one ([`errand`]).
//!
//! [`Remains`] on a body says what is to be done with it and how far that
//! is. A [`Deed`] is one such thing, done by crew on their own, on orders,
//! or by hand.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::equipment::despawn_tree;
use crate::game::equipment::Equipment;
use crate::game::grid::Grids;
use crate::game::medical::Body;
use crate::game::read;
use crate::game::world::{PersistId, Position};

pub(crate) mod errand;
pub mod flung;
pub mod holder;
pub mod places;

/// Something to do with a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed {
    /// Into a morgue drawer: the crew's own prepared for it, others
    /// stripped of everything.
    Morgue,
    /// To this tile, as they are.
    Move(Position),
    /// Out into space, `strip`ped first or with all they have.
    Space { strip: bool },
    /// Into the incinerator, likewise.
    Burn { strip: bool },
    /// Take off what they have, and leave them.
    Strip,
}

/// How things stand with a body. On those something was done with or is to
/// be done with; saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Remains {
    /// What was ordered for it, for whoever is free first.
    pub fate: Option<Deed>,
    /// The work done on preparing or stripping it, in percent of a tick.
    pub worked: u32,
    /// It is prepared, or has been stripped.
    pub ready: bool,
    /// Where it is being prepared.
    pub place: Option<Position>,
    /// The morgue tray, incinerator, chute or tile it is being taken to.
    pub to: Option<Position>,
    /// Nobody tries again on their own before this tick.
    pub again: u64,
    /// It lay in a drawer once: those who knew them were eased.
    pub laid: bool,
}

/// How things stand with `body`.
pub fn remains(world: &World, body: Entity) -> Remains {
    world.get::<Remains>(body).copied().unwrap_or_default()
}

/// Change how things stand with `body`.
pub(crate) fn note(world: &mut World, body: Entity, change: impl FnOnce(&mut Remains)) {
    let mut now = remains(world, body);
    change(&mut now);
    world.entity_mut(body).insert(now);
}

pub fn is_dead(world: &World, who: Entity) -> bool {
    world.get::<Body>(who).is_some_and(|b| b.dead)
}

/// Whether `body` is one of the player's own.
pub fn is_own(world: &World, body: Entity) -> bool {
    allegiance_of(world, body).is_player()
}

/// The dead who are not the player's own and lie about the player's grids,
/// by `PersistId`.
pub fn strangers(world: &World, grids: &Grids) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = read::with_both::<Body, Position>(world)
        .filter(|(_, body, at)| {
            body.dead && grids.get(at.grid).is_some_and(|g| g.owner.is_player())
        })
        .filter(|(e, ..)| !is_own(world, e.id()))
        .filter_map(|(e, ..)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, e)| e).collect()
}

/// `who` is gone for good with all they have, or the item with what is in
/// it.
pub(crate) fn gone(world: &mut World, what: Entity) {
    let worn = world
        .get::<Equipment>(what)
        .map(|e| e.filled().map(|(_, item)| item).collect::<Vec<_>>());
    for item in worn.unwrap_or_default() {
        despawn_tree(world, item);
    }
    despawn_tree(world, what);
}

pub(crate) fn def(world: &World) -> &crate::game::defs::BodiesDef {
    &world.resource::<Defs>().bodies
}

#[cfg(test)]
mod crew_tests;
#[cfg(test)]
mod tests;
