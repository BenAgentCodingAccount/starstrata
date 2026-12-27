//! Orders about things: fetch them, use them, carry them somewhere, leave
//! them alone; and the same done by the possessed person themself.

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::equipment::{carried, outside, rules};
use crate::game::heading::Heading;
use crate::game::jobs::JobAssignment;
use crate::game::left_alone::{self, LeftAlone};
use crate::game::pawn_orders::{can_do, closest_first, item_use, use_of, ItemUse};
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::people::people;
use crate::game::persist_index::by_id;
use crate::game::world::{Item, PlayerCommand, Position};
use crate::game::{spots, storage};

/// What is to be done with things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemOrder {
    /// Pick them up.
    Fetch,
    /// Pick them up and eat them, or put them on.
    Use,
    /// Bring them there.
    CarryTo(Position),
}

impl GameEngine {
    /// Where the item with `PersistId` `id` lies, or stands the container it
    /// is in; `None` when someone has it.
    pub fn item_at(&self, id: u64) -> Option<Position> {
        let item = by_id(&self.ecs, id).filter(|&e| self.ecs.get::<Item>(e).is_some())?;
        outside::place_of(&self.ecs, item)
    }

    /// What the item `id` is for ([`use_of`]).
    pub fn item_use(&self, id: u64) -> Option<ItemUse> {
        let item = by_id(&self.ecs, id)?;
        use_of(self.defs(), self.ecs.get::<Item>(item)?.item_type_id)
    }

    /// Whether crew leave the item `id` alone.
    pub fn is_left_alone(&self, id: u64) -> bool {
        by_id(&self.ecs, id).is_some_and(|e| self.ecs.get::<LeftAlone>(e).is_some())
    }

    /// Have crew who find their own work leave the item `id` alone, or not
    /// any more.
    pub fn leave_alone(&mut self, id: u64, on: bool) {
        left_alone::set(&mut self.ecs, id, on);
    }

    /// Whether things can be brought to `at`: open floor, a table, or a
    /// storage unit.
    pub fn can_carry_to(&self, at: Position) -> bool {
        spots::takes_things(self.defs(), self.grids(), at)
            || storage::unit_at(&self.ecs, at).is_some()
    }

    /// Have `selected` do `what` with `items`, each by the closest who can,
    /// shared out evenly; with nobody selected, by the player's people who
    /// have nothing to do. After their other orders when `append`, else in
    /// place of them. Returns who does something, or why nobody does.
    pub fn order_items(
        &mut self,
        selected: &[Entity],
        items: &[u64],
        what: ItemOrder,
        append: bool,
    ) -> Result<Vec<Entity>, &'static str> {
        let people = match selected.is_empty() {
            true => self.at_hand(),
            false => selected.to_vec(),
        };
        let mut why = "There is nothing to fetch";
        let mut given: Vec<Entity> = Vec::new();
        for &id in items {
            let (Some(from), Some(item)) = (self.item_at(id), by_id(&self.ecs, id)) else {
                continue;
            };
            if what == ItemOrder::CarryTo(from) {
                why = "It is there already";
                continue;
            }
            let mut able = closest_first(&self.ecs, &people, from);
            if able.is_empty() {
                why = "Nobody can get there";
                continue;
            }
            let fetch = PawnOrder::PickUp { item: id, from };
            able.retain(|&who| can_do(&self.ecs, who, fetch));
            why = "Nobody has room for it";
            if what == ItemOrder::Use && !able.is_empty() {
                able.retain(|&who| item_use::commands(&self.ecs, who, item).is_some());
                why = "It would do nothing for them now";
            }
            // The first of those with the least to do.
            let has = |who: &Entity| given.iter().filter(|g| *g == who).count();
            let Some(&who) = able.iter().min_by_key(|w| has(w)) else {
                continue;
            };
            let first = !given.contains(&who) && !append;
            let took = match first {
                true => self.order_now(who, fetch),
                false => self.order(who, fetch),
            };
            if !took {
                continue;
            }
            let Some(&stack) = self.ecs.get::<Item>(item) else {
                continue;
            };
            let kind = stack.item_type_id;
            match what {
                ItemOrder::Fetch => {}
                ItemOrder::Use => {
                    let at = from;
                    self.order(who, PawnOrder::Use { item: id, kind, at });
                }
                ItemOrder::CarryTo(at) => {
                    let bring = PawnOrder::Bring {
                        item: id,
                        kind,
                        count: stack.stack_count,
                        from,
                        at,
                    };
                    self.order(who, bring);
                }
            }
            given.push(who);
        }
        match given.is_empty() {
            true => Err(why),
            false => Ok(given),
        }
    }

    /// The player's people to send when nobody is picked: those with nothing
    /// to do, else those with no orders, else everyone.
    fn at_hand(&self) -> Vec<Entity> {
        let broken = |who| crate::game::mood::breakdown::is_broken(&self.ecs, who);
        let mut all: Vec<Entity> = people(&self.ecs).map(|e| e.id()).collect();
        all.retain(|&who| self.can_command(who) && !broken(who));
        let ordered = |who: &Entity| self.ecs.get::<OrderQueue>(*who).is_some();
        let works = |who: &Entity| self.ecs.get::<JobAssignment>(*who).is_some();
        let free = |busy: &dyn Fn(&Entity) -> bool| {
            let free: Vec<Entity> = all.iter().copied().filter(|w| !busy(w)).collect();
            (!free.is_empty()).then_some(free)
        };
        free(&|w| ordered(w) || works(w))
            .or_else(|| free(&ordered))
            .unwrap_or_else(|| all.clone())
    }

    /// The possessed person takes the item `id`, lying or stored in reach,
    /// and with `then_use` puts it on, eats it or treats themself with it.
    /// What they have already is only used. Says why they can't.
    pub fn take_here(&mut self, id: u64, then_use: bool) -> Result<(), &'static str> {
        let me = self.player().ok_or("Nobody is there to do it")?;
        let item = by_id(&self.ecs, id).ok_or("It is gone")?;
        let mut commands = self.taking(me, id, item)?;
        if then_use {
            let used = item_use::commands(&self.ecs, me, item);
            commands.extend(used.ok_or("It would do nothing for you now")?);
        }
        for command in commands {
            self.enqueue(command);
        }
        Ok(())
    }

    /// Whether the possessed person has the item `id` on them.
    pub fn player_has(&self, id: u64) -> bool {
        let me = self.player();
        me.is_some_and(|me| carried::find_by_id(&self.ecs, me, id).is_some())
    }

    /// The commands by which `me` gets `item` on them.
    fn taking(
        &self,
        me: Entity,
        id: u64,
        item: Entity,
    ) -> Result<Vec<PlayerCommand>, &'static str> {
        if carried::find_by_id(&self.ecs, me, id).is_some() {
            return Ok(Vec::new());
        }
        let far = "It is out of reach";
        let count = u16::MAX;
        let to = rules::pickup_place(&self.ecs, me, item);
        if outside::find_by_id(&self.ecs, me, id).is_some() {
            let to = to.ok_or("You have no room for it")?;
            return Ok(vec![PlayerCommand::MoveItem {
                item: id,
                count,
                to,
            }]);
        }
        let at = self.ecs.get::<Position>(item).ok_or(far)?;
        if !outside::in_reach(&self.ecs, me, at) {
            return Err(far);
        }
        to.ok_or("You have no room for it")?;
        let here = self.ecs.get::<Position>(me).ok_or(far)?;
        let way = |to: u16, from: u16| (i32::from(to) - i32::from(from)) as i8;
        let (dx, dy) = (way(at.x, here.x), way(at.y, here.y));
        let facing = self.ecs.get::<Heading>(me).copied().unwrap_or_default();
        let turn = Heading::ALL.into_iter().find(|h| h.reaches(dx, dy));
        let turn = turn.filter(|_| !facing.reaches(dx, dy));
        let turn = turn.map(|h| PlayerCommand::Face {
            dx: h.dx(),
            dy: h.dy(),
        });
        let take = PlayerCommand::PickUp { item: id, count };
        Ok(turn.into_iter().chain([take]).collect())
    }
}

#[cfg(test)]
mod tests;
