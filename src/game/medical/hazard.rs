//! Whether a tile would hurt someone: the air there and what they wear,
//! judged by [`exposure_dressed`] (no pressure or gas maths of its own).
//! The crew keep out of such tiles (`crate::game::systems::crew::flee`)
//! and don't take jobs in them (`crate::game::jobs::can_take_job`).

use std::cell::OnceCell;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::exposure::{air_at, dressed, exposure_dressed, gear_matters, Dressed, Exposure};
use super::{Body, Worn};
use crate::game::atmosphere::{Gas, GasMix, GAS_COUNT};
use crate::game::defs::{Defs, MedicalDef};
use crate::game::grid::Grids;
use crate::game::world::Position;

/// Judges tiles for one person, reading what they wear at most once, so a
/// search over many tiles costs little more than the air on each.
pub struct HazardCheck<'w> {
    world: &'w World,
    who: Entity,
    def: &'w MedicalDef,
    /// A whole body of theirs, breathing the air (internals off).
    body: Body,
    dressed: OnceCell<Dressed>,
}

impl<'w> HazardCheck<'w> {
    /// Tiles judged for `who`.
    pub fn new(world: &'w World, who: Entity) -> Self {
        let blood = world.get::<Body>(who).map(|b| b.blood_type);
        Self {
            world,
            who,
            def: &world.resource::<Defs>().medical,
            body: Body::whole(blood.unwrap_or_default()),
            dressed: OnceCell::new(),
        }
    }

    /// Whether standing at `at` would hurt them, as they are dressed: too
    /// little oxygen, too much carbon dioxide, vacuum, or a burning cold
    /// or heat. A breath mask and a tank with gas in it count as on:
    /// someone who can breathe from their tank is safe where only the air
    /// is bad. Judged for whole lungs, so a hurt body doesn't find every
    /// tile a hazard.
    pub fn at(&self, grids: &Grids, at: Position) -> bool {
        if self.breathing(grids, at).harmless() {
            return false;
        }
        let dressed = self.dressed();
        if dressed.tank.is_none() {
            return true;
        }
        let on_tank = Body {
            internals: true,
            ..self.body
        };
        let air = air_at(grids, at);
        !exposure_dressed(self.def, &air, &on_tank, dressed).harmless()
    }

    /// Whether nothing they wear could make air that [`safe_unsuited`]
    /// finds bad safe for them: no tank to breathe from, no seal against
    /// vacuum, nothing that keeps cold or heat out.
    pub fn is_unprotected(&self) -> bool {
        let Dressed { gear, tank } = self.dressed();
        tank.is_none() && !gear.sealed && gear.cold_pct == 0 && gear.heat_pct == 0
    }

    /// What the air at `at` does to them breathing it, in what they wear.
    fn breathing(&self, grids: &Grids, at: Position) -> Exposure {
        let air = air_at(grids, at);
        if gear_matters(self.def, &air, &self.body) {
            exposure_dressed(self.def, &air, &self.body, self.dressed())
        } else {
            exposure_dressed(self.def, &air, &self.body, &Dressed::default())
        }
    }

    fn dressed(&self) -> &Dressed {
        self.dressed.get_or_init(|| dressed(self.world, self.who))
    }
}

/// Whether the air at `at` does nobody any harm, in plain clothes.
pub fn safe_unsuited(defs: &Defs, grids: &Grids, at: Position) -> bool {
    let body = Body::whole(Default::default());
    let air = air_at(grids, at);
    exposure_dressed(&defs.medical, &air, &body, &Dressed::default()).harmless()
}

/// Whether someone in the crew's space suit (`spacewalk.ron`), breathing
/// from a tank, is safe at `at`.
pub fn safe_in_suit(defs: &Defs, grids: &Grids, at: Position) -> bool {
    let kinds = [defs.spacewalk.suit, defs.spacewalk.helmet];
    let worn = kinds.into_iter().filter_map(|k| defs.item(k));
    let keeps = worn.map(|d| (d.protection.cold_pct, d.protection.heat_pct));
    let (cold, heat) = keeps.fold((0, 0), |(cold, heat), (c, h)| {
        (cold + u32::from(c), heat + u32::from(h))
    });
    let mut oxygen = GasMix::standard();
    oxygen.amounts = [0; GAS_COUNT];
    oxygen.amounts[Gas::O2.index()] = 1000;
    let dressed = Dressed {
        gear: Worn {
            sealed: true,
            visor_open: false,
            breath_mask: true,
            cold_pct: cold.min(100),
            heat_pct: heat.min(100),
            tank: None,
        },
        tank: Some((Entity::PLACEHOLDER, oxygen)),
    };
    let body = Body {
        internals: true,
        ..Body::whole(Default::default())
    };
    exposure_dressed(&defs.medical, &air_at(grids, at), &body, &dressed).harmless()
}

/// Whether standing at `at` would hurt `who` ([`HazardCheck::at`]).
pub fn is_hazard_tile(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    HazardCheck::new(world, who).at(grids, at)
}

/// Whether `who` should breathe from their tank at `at`: they can (a
/// breath mask and a tank with gas), they aren't, and the air there would
/// not give them a good breath (too little oxygen, too much carbon
/// dioxide, or none at all). In vacuum it helps them breathe while they
/// get out, even if it can't keep the cold or the low pressure off.
pub fn wants_internals(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let Some(body) = world.get::<Body>(who) else {
        return false;
    };
    if body.internals || body.dead {
        return false;
    }
    let check = HazardCheck::new(world, who);
    let here = check.breathing(grids, at);
    (!here.breath_ok || here.hypercapnia) && check.dressed().tank.is_some()
}

/// Whether `who` breathes from a tank they no longer need: the air at
/// `at` does them no harm without it.
pub fn done_with_internals(world: &World, grids: &Grids, who: Entity, at: Position) -> bool {
    let Some(body) = world.get::<Body>(who) else {
        return false;
    };
    if !body.internals || body.dead {
        return false;
    }
    HazardCheck::new(world, who).breathing(grids, at).harmless()
}
