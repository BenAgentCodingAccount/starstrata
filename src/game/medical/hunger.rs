//! Hunger (`docs/design/food.md`): it grows by a second at a time, and a
//! meal takes some of it off. Hungry people eat when they are free; long
//! unfed they are weak, slow to walk and to work; past that they starve,
//! which counts against health and only eating takes away. The numbers are
//! in `medical.ron` (`hunger`), what food is worth in `items.ron` (`food`).
//!
//! Only the player's people go hungry: nobody feeds the others.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::Body;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::{Defs, FoodDef, MedicalDef};
use crate::game::schedule::TickCount;
use crate::game::world::Item;

/// How hungry someone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Appetite {
    Fed,
    /// Would eat.
    Hungry,
    /// Slowed by it.
    Weak,
    /// Being hurt by it.
    Starving,
}

impl Body {
    /// How hungry it is.
    pub fn appetite(&self, def: &MedicalDef) -> Appetite {
        let h = &def.hunger;
        match self.hunger {
            n if n >= h.starving => Appetite::Starving,
            n if n >= h.weak => Appetite::Weak,
            n if n >= h.hungry => Appetite::Hungry,
            _ => Appetite::Fed,
        }
    }

    /// One step of hunger, a second of it.
    fn hunger_on(&mut self, def: &MedicalDef) {
        let h = &def.hunger;
        self.hunger = self.hunger.saturating_add(1).min(h.starving);
        match self.appetite(def) {
            Appetite::Starving => {
                self.starved = self
                    .starved
                    .saturating_add(h.starve)
                    .min(def.max_whole_body);
            }
            Appetite::Weak => {}
            _ => self.starved = self.starved.saturating_sub(h.recover),
        }
        self.check_death(def);
    }

    /// Eat something worth `food`.
    pub fn eat(&mut self, def: &MedicalDef, food: &FoodDef) {
        self.hunger = self.hunger.saturating_sub(food.feeds);
        self.starved = self.starved.saturating_sub(def.hunger.relief);
    }
}

/// `item`'s worth as food, if it is any.
pub fn food_def(world: &World, item: Entity) -> Option<&FoodDef> {
    let kind = world.get::<Item>(item)?.item_type_id;
    world.resource::<Defs>().item(kind)?.food.as_ref()
}

/// How hungry `who` is.
pub fn appetite(world: &World, who: Entity) -> Appetite {
    let def = &world.resource::<Defs>().medical;
    let body = world.get::<Body>(who).filter(|b| !b.dead);
    body.map_or(Appetite::Fed, |b| b.appetite(def))
}

/// A tick of hunger for `everyone`: nothing but once every so many ticks.
pub(super) fn hunger_all(world: &mut World, everyone: &[Entity]) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let def = world.resource::<Defs>().medical.clone();
    if !(tick + 1).is_multiple_of(u64::from(def.hunger.every)) {
        return;
    }
    for &who in everyone {
        if !allegiance_of(world, who).is_player() {
            continue;
        }
        if let Some(mut body) = world.get_mut::<Body>(who).filter(|b| !b.dead) {
            body.hunger_on(&def);
        }
    }
}
