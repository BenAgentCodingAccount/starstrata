//! What free crew do with the building materials and fuel already in their
//! hands: what a wall they took down gave back, or a haul they were called
//! away from. It is a haul like any other ([`JobKind`]), begun at the
//! delivery.
//!
//! 1. Before any job is handed out, to a blueprint that lacks it
//!    ([`supply`]): the nearest by steps, then the lowest `PersistId`.
//! 2. Left with no other job, to a stockpile that takes it, as loose things
//!    are ([`super::tidy`]); with none, down where they stand if that is on
//!    one of the player's grids, for others to find ([`stow`]).
//!
//! Tools, weapons, medicine and what is worn or in a bag stay with them.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::outside::Outing;
use super::{board, in_hazard, JobAssignment, JobKind, JobStage, STOCKPILE_OWNER};
use crate::game::blueprint::{suits, unclaimed_missing};
use crate::game::defence::UnderArms;
use crate::game::defs::StockpileFilter;
use crate::game::equipment::{rules, Equipment};
use crate::game::fire::extinguish;
use crate::game::grid::Grids;
use crate::game::pawn_orders::steps_to;
use crate::game::read;
use crate::game::reservations::{reserve, ReservedFor};
use crate::game::storage::stockpile::Stockpiles;
use crate::game::world::{Item, PersistId, Position};
use crate::game::Defs;

/// The materials, fuel, fire extinguishers and arms to put away in `who`'s hands
/// that nobody claimed: `(stack,
/// its PersistId)`, the active hand first.
pub(super) fn in_hands(world: &World, who: Entity) -> Vec<(Entity, u64)> {
    let Some(equipment) = world.get::<Equipment>(who) else {
        return Vec::new();
    };
    let defs = world.resource::<Defs>();
    let spare = |item: Entity| {
        let kind = world.get::<Item>(item)?.item_type_id;
        let group = defs.resource_category(kind);
        let id = world.get::<PersistId>(item)?.0;
        let under = world.get::<UnderArms>(who);
        let out = world.get::<Outing>(who);
        let put_away = under.is_some_and(|u| u.stand_down && u.taken.contains(&id))
            || out.is_some_and(|o| o.coming_in && o.taken.contains(&id))
            || matches!(group, StockpileFilter::Materials | StockpileFilter::Fuel)
            || extinguish::is_extinguisher(world, item);
        let ours = put_away && world.get::<ReservedFor>(item).is_none();
        ours.then_some((item, world.get::<PersistId>(item)?.0))
    };
    equipment
        .filled()
        .filter(|(slot, _)| slot.is_hand())
        .filter_map(|(_, item)| spare(item))
        .collect()
}

/// Send each of `free` who holds something a blueprint lacks there with it.
/// Whoever goes is taken out of `free`.
pub(super) fn supply(world: &mut World, grids: &Grids, free: &mut Vec<Entity>) {
    free.retain(|&who| {
        let job = in_hands(world, who)
            .into_iter()
            .find_map(|(item, id)| Some((item, wanted_by(world, grids, who, item, id)?)));
        job.is_none_or(|(item, job)| !deliver(world, who, item, job))
    });
}

/// The haul of `item`, in `who`'s hands, to the nearest blueprint that
/// lacks some and that nobody brings any.
fn wanted_by(world: &World, grids: &Grids, who: Entity, item: Entity, id: u64) -> Option<JobKind> {
    let stack = *world.get::<Item>(item)?;
    let here = *world.get::<Position>(who)?;
    let coming = |bp: u64| {
        read::with::<JobAssignment>(world).any(|(_, a)| {
            matches!(a.job, JobKind::HaulToBlueprint { blueprint, item_type, .. }
                if blueprint == bp && item_type == stack.item_type_id)
        })
    };
    board::blueprints(world, grids)
        .into_iter()
        .filter_map(|(bp_id, bp, at)| {
            unclaimed_missing(world, bp)
                .into_iter()
                .find(|&(kind, _)| kind == stack.item_type_id && !coming(bp_id))?;
            if !suits(world, bp, stack) {
                return None;
            }
            let target = board::drop_target(world, grids, bp, at)?;
            if in_hazard(world, grids, who, here, target) {
                return None;
            }
            let steps = steps_to(world.resource::<Defs>(), grids, here, target, false)?;
            let job = JobKind::HaulToBlueprint {
                blueprint: bp_id,
                item_type: stack.item_type_id,
                count: stack.stack_count,
                source: here,
                source_item: id,
                target,
            };
            Some((steps, bp_id, job))
        })
        .min_by_key(|&(steps, bp, _)| (steps, bp))
        .map(|(.., job)| job)
}

/// Send each of `free` who holds materials or fuel to put them away, or
/// have them put them down where they are when there is nowhere to. Whoever
/// goes is taken out of `free`. Returns the stockpiles as they are after it,
/// if they were looked at, for tidying to go on with.
pub(super) fn stow(world: &mut World, grids: &Grids, free: &mut Vec<Entity>) -> Option<Stockpiles> {
    // Surveyed when first needed, then kept up with what is sent there.
    let mut piles = None;
    let alight = !extinguish::on_players_grids(world, grids).is_empty();
    free.retain(|&who| {
        let Some(&here) = world.get::<Position>(who) else {
            return true;
        };
        for (item, id) in in_hands(world, who) {
            // Kept at hand until the fires are out.
            if alight && extinguish::is_extinguisher(world, item) {
                continue;
            }
            let target = piles
                .get_or_insert_with(|| super::tidy::surveyed(world, grids))
                .target(world, grids, item, here)
                .filter(|&to| !in_hazard(world, grids, who, here, to));
            if let Some(target) = target {
                let count = world.get::<Item>(item).map_or(0, |i| i.stack_count);
                let job = JobKind::HaulToStockpile {
                    item: id,
                    count,
                    source: here,
                    target,
                };
                let sent = deliver(world, who, item, job);
                if let Some(piles) = piles.as_mut().filter(|_| sent) {
                    piles.bring(world, item, target, count);
                }
                return !sent;
            }
            if grids.get(here.grid).is_some_and(|g| g.owner.is_player()) {
                // It can only fail for want of a floor under them.
                let _ = rules::drop_item(world, who, item, u16::MAX);
                // It may lie on a stockpile now.
                piles = None;
            }
        }
        true
    });
    piles
}

/// Claim `item`, in `who`'s hands, for `job`, and give it them from the
/// delivery on. Whether it was theirs to claim.
pub(super) fn deliver(world: &mut World, who: Entity, item: Entity, job: JobKind) -> bool {
    let me = world.get::<PersistId>(who).map(|p| p.0);
    let owner = job.fetches().map_or(STOCKPILE_OWNER, |(owner, _)| owner);
    let claimed = reserve(world, item, owner, me);
    if claimed {
        world.entity_mut(who).insert(JobAssignment {
            job,
            stage: JobStage::Deliver,
            acted: false,
        });
    }
    claimed
}
