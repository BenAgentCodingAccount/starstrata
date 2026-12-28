//! What the player ordered done to someone (`docs/design/organs.md`): a
//! list on them, first to last, that waits until a surgeon, the part, the
//! tools and a table are there ([`crate::game::jobs::care`]). Anyone who
//! carries an order out strikes it off, the possessed as well as the crew.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::surgery::OperationKind;
use super::{Body, Organ};

/// One thing to be done to someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MedicalOrder {
    /// Treat all their wounds, small ones too.
    Tend,
    /// Take out what is in this socket, and leave it empty.
    Extract(Organ),
    /// Put this item in, in place of whatever is there.
    Install { organ: Organ, item: u64 },
}

impl MedicalOrder {
    /// The operation it takes on `body`, as it is now.
    pub fn operation(self, body: &Body) -> Option<(OperationKind, Organ)> {
        match self {
            Self::Tend => None,
            Self::Extract(organ) => Some((OperationKind::Remove, organ)),
            Self::Install { organ, .. } if body.is_missing(organ) => {
                Some((OperationKind::Insert, organ))
            }
            Self::Install { organ, .. } => Some((OperationKind::Replace, organ)),
        }
    }

    /// The socket it is about.
    pub fn organ(self) -> Option<Organ> {
        match self {
            Self::Tend => None,
            Self::Extract(organ) | Self::Install { organ, .. } => Some(organ),
        }
    }
}

/// The orders on someone, first to last. Never empty. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MedicalOrders(pub Vec<MedicalOrder>);

/// The orders on `who`.
pub fn orders_of(world: &World, who: Entity) -> &[MedicalOrder] {
    world.get::<MedicalOrders>(who).map_or(&[], |o| &o.0)
}

/// Add `order` for `who`, in place of one about the same socket. The brain
/// stays where it is, and there is nothing to take out of an empty socket
/// or to dress on the dead.
pub fn add(world: &mut World, who: Entity, order: MedicalOrder) -> bool {
    let Some(body) = world.get::<Body>(who) else {
        return false;
    };
    let makes_sense = match order {
        MedicalOrder::Tend => !body.dead,
        MedicalOrder::Extract(organ) => organ != Organ::Brain && !body.is_missing(organ),
        MedicalOrder::Install { organ, .. } => organ != Organ::Brain,
    };
    if !makes_sense {
        return false;
    }
    let mut all = orders_of(world, who).to_vec();
    // One part goes into one socket.
    let item = |o: &MedicalOrder| match *o {
        MedicalOrder::Install { item, .. } => Some(item),
        _ => None,
    };
    all.retain(|o| o.organ() != order.organ() && (item(o).is_none() || item(o) != item(&order)));
    all.push(order);
    set(world, who, all);
    true
}

/// Take the order at `place` off `who`'s list.
pub fn cancel(world: &mut World, who: Entity, place: usize) -> bool {
    let mut all = orders_of(world, who).to_vec();
    if place >= all.len() {
        return false;
    }
    all.remove(place);
    set(world, who, all);
    true
}

/// What `is_done` of `who`'s orders are struck off.
pub(super) fn done(world: &mut World, who: Entity, is_done: impl Fn(MedicalOrder) -> bool) {
    let all = orders_of(world, who);
    if all.iter().any(|&o| is_done(o)) {
        let left = all.iter().copied().filter(|&o| !is_done(o)).collect();
        set(world, who, left);
    }
}

/// Everything there was to tend on `who` has been.
pub fn tended(world: &mut World, who: Entity) {
    done(world, who, |o| o == MedicalOrder::Tend);
}

fn set(world: &mut World, who: Entity, all: Vec<MedicalOrder>) {
    if all.is_empty() {
        world.entity_mut(who).remove::<MedicalOrders>();
    } else {
        world.entity_mut(who).insert(MedicalOrders(all));
    }
}

/// The item chosen for `organ` of `who`.
pub fn chosen(world: &World, who: Entity, organ: Organ) -> Option<u64> {
    orders_of(world, who).iter().find_map(|&o| match o {
        MedicalOrder::Install { organ: o, item } if o == organ => Some(item),
        _ => None,
    })
}
