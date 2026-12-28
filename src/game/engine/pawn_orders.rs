//! Giving people orders ([`crate::game::pawn_orders`]).

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::looting::Looting;
use crate::game::medical::Treating;
use crate::game::pawn_orders::{can_do, closest_first, spread, GraceWait, OrderQueue, PawnOrder};
use crate::game::world::{
    MoveSpeed, OpenedDoor, Path, PersistId, Position, StepCooldown, WorkingOn,
};

impl GameEngine {
    /// Give `who` an order, after those they have. Returns whether they
    /// take it ([`GameEngine::can_command`]; nobody broken down does).
    pub fn order(&mut self, who: Entity, order: PawnOrder) -> bool {
        if !self.can_command(who) || crate::game::mood::breakdown::is_broken(&self.ecs, who) {
            return false;
        }
        let mut person = self.ecs.entity_mut(who);
        person.remove::<GraceWait>();
        // What walking a path takes, at crew pace.
        if !person.contains::<Path>() {
            person.insert(Path(Vec::new()));
        }
        if !person.contains::<StepCooldown>() {
            person.insert(StepCooldown(0));
        }
        if !person.contains::<OpenedDoor>() {
            person.insert(OpenedDoor(Vec::new()));
        }
        if !person.contains::<MoveSpeed>() {
            person.insert(MoveSpeed::CREW);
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

    /// Give `order` to the closest of `selected` who can do it as things are;
    /// after their other orders when `append`, else in place of them.
    /// Appending, when nobody can do it yet, it goes to the closest who has
    /// orders: those may be to fetch what it takes. Returns who got it.
    pub fn order_closest(
        &mut self,
        selected: &[Entity],
        order: PawnOrder,
        append: bool,
    ) -> Option<Entity> {
        let closest = closest_first(&self.ecs, selected, order.at());
        let able = closest.iter().find(|&&who| can_do(&self.ecs, who, order));
        let busy = |who: &&Entity| append && self.ecs.get::<OrderQueue>(**who).is_some();
        let who = *able.or_else(|| closest.iter().find(busy))?;
        self.give(who, order, append).then_some(who)
    }

    /// Send those of `selected` who can get there to `to`, each to a tile of
    /// their own that nobody else stands on or is going to. Returns how many
    /// went.
    pub fn order_move(&mut self, selected: &[Entity], to: Position, append: bool) -> usize {
        let going = closest_first(&self.ecs, selected, to);
        let tiles = spread(&self.ecs, to, &going);
        going
            .into_iter()
            .zip(tiles)
            .filter(|&(who, tile)| self.give(who, PawnOrder::Move(tile), append))
            .count()
    }

    /// Send those of `selected` with a gun to shoot after the enemy `foe`.
    /// Returns how many went.
    pub fn order_attack(&mut self, selected: &[Entity], foe: u64, append: bool) -> usize {
        let at = crate::game::persist_index::by_id(&self.ecs, foe)
            .and_then(|f| self.ecs.get::<Position>(f).copied());
        let Some(at) = at else {
            return 0;
        };
        let order = PawnOrder::Attack { who: foe, at };
        let mut able = closest_first(&self.ecs, selected, at);
        able.retain(|&who| can_do(&self.ecs, who, order));
        able.into_iter()
            .filter(|&who| self.give(who, order, append))
            .count()
    }

    /// Send those of `selected` who can get there to `to`, to stay there and
    /// shoot at what comes in sight. Returns how many went.
    pub fn order_hold(&mut self, selected: &[Entity], to: Position, append: bool) -> usize {
        let going = closest_first(&self.ecs, selected, to);
        let tiles = spread(&self.ecs, to, &going);
        going
            .into_iter()
            .zip(tiles)
            .filter(|&(who, tile)| self.give(who, PawnOrder::Hold(tile), append))
            .count()
    }

    pub(crate) fn give(&mut self, who: Entity, order: PawnOrder, append: bool) -> bool {
        if append {
            self.order(who, order)
        } else {
            self.order_now(who, order)
        }
    }

    /// Take back `who`'s orders: they stop where they are, and stop what they
    /// are doing. A site they began keeps its progress and materials.
    pub fn clear_orders(&mut self, who: Entity) {
        let Some(mut person) = self.ecs.get_entity_mut(who) else {
            return;
        };
        person.remove::<(WorkingOn, Treating, Looting)>();
        let Some(queue) = person.take::<OrderQueue>() else {
            return;
        };
        if matches!(queue.orders.front(), Some(PawnOrder::Body { .. })) {
            person.remove::<crate::game::pull::Pulling>();
        }
        if let Some(mut path) = person.get_mut::<Path>() {
            path.0.clear();
        }
        // Its commands may still be waiting for the next tick.
        if let Some(id) = person.get::<PersistId>().filter(|_| queue.acted) {
            self.orders.forget(id.0);
        }
    }
}
