//! Items set aside for a job: a [`ReservedFor`] on an item stack says who
//! claimed it (`owner`, by `PersistId`: a site, say) and who carries it
//! there (`hauler`, if anyone yet).
//!
//! A reservation never stops anyone handling the item: picking it up,
//! moving it, dropping or using it, pulling it along. Doing any of that
//! takes the reservation off (the job finds other stock), except when it is
//! the hauler named in it who lifts it: they keep the claim while carrying
//! it, and [`delivered`] clears only the hauler once it is where it was
//! going. An item destroyed takes its reservation with it.
//!
//! An item has at most one reservation: [`reserve`] refuses a second.
//! Haulers claim what they fetch for a blueprint ([`crate::game::jobs`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::world::{Item, PersistId};

/// Who claimed this item stack, and who is bringing it. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReservedFor {
    /// The `PersistId` of what claimed it.
    pub owner: u64,
    /// The `PersistId` of who carries it there, once someone does.
    pub hauler: Option<u64>,
}

/// Claim `item` for `owner`, carried by `hauler`. Refused (false, nothing
/// changed) unless it is an item that nobody has claimed yet.
pub fn reserve(world: &mut World, item: Entity, owner: u64, hauler: Option<u64>) -> bool {
    let free = world.get::<Item>(item).is_some() && world.get::<ReservedFor>(item).is_none();
    if free {
        world.entity_mut(item).insert(ReservedFor { owner, hauler });
    }
    free
}

/// `who` handled `item` (picked it up, moved, dropped, used or pulled it):
/// it is no longer set aside, unless `who` is its hauler.
pub fn handled(world: &mut World, who: Entity, item: Entity) {
    let Some(claim) = world.get::<ReservedFor>(item).copied() else {
        return;
    };
    let mover = world.get::<PersistId>(who).map(|id| id.0);
    if claim.hauler.is_none() || claim.hauler != mover {
        world.entity_mut(item).remove::<ReservedFor>();
    }
}

/// `item` reached the tile it was going to: it stays claimed, and nobody
/// carries it any more.
pub fn delivered(world: &mut World, item: Entity) {
    if let Some(mut claim) = world.get_mut::<ReservedFor>(item) {
        claim.hauler = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;
    use crate::game::world::{PlayerCommand, Position};
    use crate::game::GameEngine;

    fn stack_at(engine: &mut GameEngine, x: u16, y: u16, count: u16) -> Entity {
        let item = engine.defs().new_item(4, count);
        engine.spawn_with_id((Position::primary(x, y), item))
    }

    #[test]
    fn a_stack_is_claimed_once() {
        let mut engine = GameEngine::new_with_test_room();
        let item = stack_at(&mut engine, 5, 5, 3);
        assert!(reserve(&mut engine.ecs, item, 7, None));
        assert!(!reserve(&mut engine.ecs, item, 8, None), "a second claim");
        let claim = engine.ecs.get::<ReservedFor>(item).copied();
        assert_eq!(
            claim,
            Some(ReservedFor {
                owner: 7,
                hauler: None
            })
        );
        let player = engine.player().unwrap();
        assert!(!reserve(&mut engine.ecs, player, 7, None), "not an item");
    }

    #[test]
    fn picking_it_up_takes_the_claim_off() {
        let mut engine = GameEngine::new_with_test_room();
        let at = engine.player_position().unwrap();
        let item = stack_at(&mut engine, at.x, at.y, 3);
        reserve(&mut engine.ecs, item, 7, Some(99));
        let id = engine.ecs.get::<PersistId>(item).unwrap().0;
        engine.enqueue(PlayerCommand::PickUp { item: id, count: 3 });
        engine.tick();
        assert!(engine.ecs.get::<Position>(item).is_none(), "picked up");
        assert!(engine.ecs.get::<ReservedFor>(item).is_none());
    }

    #[test]
    fn the_hauler_keeps_it_until_it_is_delivered() {
        let mut engine = GameEngine::new_with_test_room();
        let at = engine.player_position().unwrap();
        let player = engine.player().unwrap();
        let me = engine.ecs.get::<PersistId>(player).unwrap().0;
        let item = stack_at(&mut engine, at.x, at.y, 3);
        reserve(&mut engine.ecs, item, 7, Some(me));
        let id = engine.ecs.get::<PersistId>(item).unwrap().0;
        engine.enqueue(PlayerCommand::PickUp { item: id, count: 3 });
        engine.tick();
        assert!(engine.ecs.get::<Position>(item).is_none(), "picked up");
        assert_eq!(
            engine.ecs.get::<ReservedFor>(item).map(|c| c.hauler),
            Some(Some(me))
        );
        delivered(&mut engine.ecs, item);
        let claim = engine.ecs.get::<ReservedFor>(item).copied();
        assert_eq!(
            claim,
            Some(ReservedFor {
                owner: 7,
                hauler: None
            })
        );
    }

    #[test]
    fn a_claimed_stack_is_still_the_players_to_take() {
        let mut engine = GameEngine::new_with_test_room();
        let at = engine.player_position().unwrap();
        let player = engine.player().unwrap();
        let item = stack_at(&mut engine, at.x, at.y, 3);
        reserve(&mut engine.ecs, item, 7, None);
        let id = engine.ecs.get::<PersistId>(item).unwrap().0;
        engine.enqueue(PlayerCommand::PickUp { item: id, count: 2 });
        engine.tick();
        assert_eq!(held(&engine, player, 4), 2, "taken despite the claim");
        assert!(
            engine.ecs.get::<ReservedFor>(item).is_some(),
            "the rest left lying keeps it"
        );
    }
}
