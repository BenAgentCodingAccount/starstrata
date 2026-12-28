//! Saying what becomes of the dead ([`crate::game::remains`]): orders for
//! those selected, and for all the enemies lying about at once.

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::pawn_orders::{can_do, closest_first, spread, PawnOrder};
use crate::game::persist_index::by_id;
use crate::game::remains::{is_dead, note, strangers, Deed};
use crate::game::world::{Item, PlayerCommand, Position};

impl GameEngine {
    /// Have `deed` done with the `bodies`, each by the closest of `selected`
    /// who can and has none yet. What nobody of them can do now is left to
    /// whoever is free, once it can be done. Returns who went.
    pub fn order_bodies(
        &mut self,
        selected: &[Entity],
        bodies: &[u64],
        deed: Deed,
        append: bool,
    ) -> Vec<Entity> {
        let dead: Vec<(u64, Entity, Position)> = bodies
            .iter()
            .filter_map(|&id| {
                let body = by_id(&self.ecs, id).filter(|&b| is_dead(&self.ecs, b))?;
                Some((id, body, *self.ecs.get::<Position>(body)?))
            })
            .collect();
        // Each of several to a tile of its own.
        let tiles = match deed {
            Deed::Move(to) => {
                let who: Vec<Entity> = dead.iter().map(|d| d.1).collect();
                spread(&self.ecs, to, &who)
            }
            _ => Vec::new(),
        };
        let mut went = Vec::new();
        for (i, (body, entity, at)) in dead.into_iter().enumerate() {
            let deed = tiles.get(i).map_or(deed, |&to| Deed::Move(to));
            let order = PawnOrder::Body { body, deed, at };
            let near = closest_first(&self.ecs, selected, at);
            let mut near = near.into_iter().filter(|who| !went.contains(who));
            let able = near.find(|&who| can_do(&self.ecs, who, order));
            match able.filter(|&who| self.give(who, order, append)) {
                Some(who) => went.push(who),
                None => note(&mut self.ecs, entity, |r| {
                    (r.fate, r.again) = (Some(deed), 0);
                }),
            }
        }
        went
    }

    /// Have every dead enemy on the player's grids burnt, `strip`ped first
    /// or with all they have, by whoever is free. Returns how many.
    pub fn burn_strangers(&mut self, strip: bool) -> usize {
        let all = strangers(&self.ecs, self.grids());
        for &body in &all {
            note(&mut self.ecs, body, |r| {
                (r.fate, r.again) = (Some(Deed::Burn { strip }), 0);
            });
        }
        all.len()
    }

    /// The command by which the possessed throws the body or thing `id` into
    /// space, if they could from where they stand.
    pub fn throw_out(&self, id: u64) -> Option<PlayerCommand> {
        let world = &self.ecs;
        let what = by_id(world, id)?;
        let loose = is_dead(world, what) || world.get::<Item>(what).is_some();
        let here = *world.get::<Position>(self.player()?)?;
        let way = crate::game::remains::places::way_off(self.grids(), self.defs(), here);
        (loose && way.is_some()).then_some(PlayerCommand::ThrowOut { target: id })
    }
}
