//! Giving people orders ([`crate::game::pawn_orders`]).

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::pawn_orders::{GraceWait, OrderQueue, PawnOrder};
use crate::game::world::{OpenedDoor, Path, PersistId, StepCooldown, WorkingOn};

impl GameEngine {
    /// Give `who` an order, after those they have. Returns whether they
    /// take it ([`GameEngine::can_command`]).
    pub fn order(&mut self, who: Entity, order: PawnOrder) -> bool {
        if !self.can_command(who) {
            return false;
        }
        let mut person = self.ecs.entity_mut(who);
        person.remove::<GraceWait>();
        // What walking a path takes; only crew are made with it.
        if !person.contains::<Path>() {
            person.insert(Path(Vec::new()));
        }
        if !person.contains::<StepCooldown>() {
            person.insert(StepCooldown(0));
        }
        if !person.contains::<OpenedDoor>() {
            person.insert(OpenedDoor(Vec::new()));
        }
        let mut queue = person.take::<OrderQueue>().unwrap_or_default();
        queue.orders.push_back(order);
        person.insert(queue);
        true
    }

    /// Give `who` an order in place of those they have.
    pub fn order_now(&mut self, who: Entity, order: PawnOrder) -> bool {
        self.clear_orders(who);
        self.order(who, order)
    }

    /// Take back `who`'s orders: they stop where they are. A site they began
    /// keeps its progress and materials.
    pub fn clear_orders(&mut self, who: Entity) {
        let Some(mut person) = self.ecs.get_entity_mut(who) else {
            return;
        };
        let Some(queue) = person.take::<OrderQueue>() else {
            return;
        };
        person.remove::<WorkingOn>();
        if let Some(mut path) = person.get_mut::<Path>() {
            path.0.clear();
        }
        // Its commands may still be waiting for the next tick.
        if let Some(id) = person.get::<PersistId>().filter(|_| queue.acted) {
            self.orders.forget(id.0);
        }
    }
}
