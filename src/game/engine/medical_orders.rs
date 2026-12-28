//! Ordering operations and care for someone ([`crate::game::medical::orders`]).

use super::GameEngine;
use crate::game::medical::orders::{self, MedicalOrder};
use crate::game::medical::surgery::parts::part_of;
use crate::game::persist_index::by_id;
use crate::game::world::Item;

impl GameEngine {
    /// Have `order` done to the person `id`: one of the player's, one of
    /// the dead or an enemy who is down. Whether it makes sense.
    pub fn order_care(&mut self, id: u64, order: MedicalOrder) -> bool {
        let Some(who) = by_id(&self.ecs, id).filter(|_| self.body_sheet(id).is_some()) else {
            return false;
        };
        if let MedicalOrder::Install { organ, item } = order {
            let part = by_id(&self.ecs, item).and_then(|i| self.ecs.get::<Item>(i));
            let kind = part
                .and_then(|i| part_of(&self.ecs, i))
                .map(|(kind, _)| kind);
            if kind != Some(organ.kind()) {
                return false;
            }
        }
        orders::add(&mut self.ecs, who, order)
    }

    /// Take the order at `place` off the list of the person `id`.
    pub fn cancel_care(&mut self, id: u64, place: usize) -> bool {
        by_id(&self.ecs, id).is_some_and(|who| orders::cancel(&mut self.ecs, who, place))
    }
}
