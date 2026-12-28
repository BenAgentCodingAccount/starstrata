//! Crew see to the dead (docs/design/bodies.md): their own go to the morgue
//! by themselves, others wherever they were ordered to go. It comes after
//! fires, the hurt and meals and before all other work, one person to a
//! body, and never with enemies about. The doing of it is
//! [`crate::game::remains::errand`].
//!
//! What the dead have on them is also the last resort of whoever lacks
//! something ([`on_bodies`]): it is taken off and laid on the floor, where
//! the next look for it finds it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::dispatch::{best_for, Regions};
use super::{abort, JobAssignment, JobKind};
use crate::game::ai::foes::everyone;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::equipment::carried::{carried, find_by_id};
use crate::game::equipment::{rules, Location};
use crate::game::grid::{GridOwner, Grids};
use crate::game::left_alone::LeftAlone;
use crate::game::looting::Looting;
use crate::game::medical::hazard::{safe_in_suit, safe_unsuited};
use crate::game::medical::orders::orders_of;
use crate::game::medical::{is_downed, Body};
use crate::game::pull::Pulling;
use crate::game::read;
use crate::game::remains::errand::{self, Went};
use crate::game::remains::holder::Kind;
use crate::game::remains::{is_dead, is_own, places, remains, Deed};
use crate::game::reservations::ReservedFor;
use crate::game::schedule::TickCount;
use crate::game::world::{PersistId, Position};

fn tick(world: &World) -> u64 {
    world.get_resource::<TickCount>().map_or(0, |t| t.0)
}

/// Whether an enemy is up on one of the player's grids.
pub(super) fn enemies_about(world: &World, grids: &Grids) -> bool {
    everyone(world).into_iter().any(|f| {
        f.side.is_hostile_to(GridOwner::Player)
            && grids.get(f.at.grid).is_some_and(|g| g.owner.is_player())
            && !is_downed(world, f.who)
    })
}

/// The dead who lie on the player's grids, by `PersistId`.
fn lying(world: &World, grids: &Grids) -> Vec<(u64, Entity, Position)> {
    let mut found: Vec<_> = read::with_both::<Body, Position>(world)
        .filter(|(_, body, at)| {
            body.dead && grids.get(at.grid).is_some_and(|g| g.owner.is_player())
        })
        .filter_map(|(e, _, &at)| Some((e.get::<PersistId>()?.0, e.id(), at)))
        .collect();
    found.sort_unstable_by_key(|&(id, ..)| id);
    found
}

/// Those nobody does anything with now, neither crew nor the player.
fn left_to_do(world: &World, grids: &Grids) -> Vec<(u64, Entity, Position)> {
    let mut all = lying(world, grids);
    if all.is_empty() {
        return all;
    }
    let mut busy = places::seen_to(world);
    busy.extend(read::with::<Pulling>(world).map(|(_, p)| p.0));
    busy.extend(read::with::<Looting>(world).map(|(_, l)| l.from));
    // Whoever a surgeon is still to see waits for that.
    all.retain(|&(id, who, _)| !busy.contains(&id) && orders_of(world, who).is_empty());
    all
}

/// What is to be done with each of the dead: what was ordered, and with the
/// crew's own what is always done. Whether it takes a suit goes with it.
fn open(world: &World, grids: &Grids) -> Vec<(JobKind, bool)> {
    let now = tick(world);
    let mut all = left_to_do(world, grids);
    all.retain(|&(_, body, _)| {
        let state = remains(world, body);
        state.again <= now && (state.fate.is_some() || is_own(world, body))
    });
    if all.is_empty() || enemies_about(world, grids) {
        return Vec::new();
    }
    let drawers = places::units(grids, Kind::Drawers);
    let chutes = places::units(grids, Kind::Chute);
    let defs = world.resource::<Defs>();
    let job = |(id, body, at): (u64, Entity, Position)| {
        let deed = remains(world, body).fate.unwrap_or(Deed::Morgue);
        if places::is_laid_out(world, &drawers, at) {
            return None; // the player looks at them
        }
        if deed == Deed::Morgue {
            let mut free = drawers.iter();
            let free = free.any(|&(d, _)| places::takes(world, grids, Kind::Drawers, d, id));
            let waits = places::is_beside_drawers(world, &drawers, at);
            if drawers.is_empty() || (!free && waits) {
                return None;
            }
        }
        let mut chute = chutes.iter();
        let chute = chute.any(|&(c, _)| places::takes(world, grids, Kind::Chute, c, id));
        let by_hand = matches!(deed, Deed::Space { .. }) && !chute;
        let airless = !safe_unsuited(defs, grids, at) && safe_in_suit(defs, grids, at);
        Some((JobKind::Body { body: id, deed, at }, by_hand || airless))
    };
    all.into_iter().filter_map(job).collect()
}

/// Whether there is something to do for the dead now.
#[cfg(test)]
pub(crate) fn sees_to_the_dead(world: &World, grids: &Grids) -> bool {
    !open(world, grids).is_empty()
}

/// Send some of `free` to see to the dead; whoever goes is taken off it.
pub(super) fn assign(world: &mut World, grids: &Grids, free: &mut Vec<Entity>) {
    let every = u64::from(world.resource::<Defs>().bodies.look_ticks).max(1);
    if free.is_empty() || !tick(world).is_multiple_of(every) {
        return;
    }
    let mut known = Regions::default();
    for (job, suited) in open(world, grids) {
        if suited {
            continue; // [`super::outside`]
        }
        if let Some(i) = best_for(world, grids, free, &job, &mut known) {
            let who = free.remove(i);
            world.entity_mut(who).insert(JobAssignment::new(job));
        }
    }
}

/// What takes someone in a suit: bodies where there is no air, and throwing
/// one out by hand for want of a chute.
pub(super) fn suit_jobs(world: &World, grids: &Grids) -> Vec<JobKind> {
    let all = open(world, grids).into_iter();
    all.filter(|(_, suited)| *suited).map(|(j, _)| j).collect()
}

/// A tick of `who` seeing to the body `id`.
pub(super) fn work(world: &mut World, grids: &Grids, who: Entity, id: u64, deed: Deed) {
    if errand::step(world, grids, who, id, deed) != Went::On {
        abort(world, who);
    }
}

/// The job of taking something `wanted` off one of the dead: the first of
/// the others who has some, then of the crew's own. Never what the crew's
/// own are left in, nor with enemies about.
pub(crate) fn on_bodies(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(Entity) -> bool,
) -> Option<JobKind> {
    let mut all = left_to_do(world, grids);
    if all.is_empty() || enemies_about(world, grids) {
        return None;
    }
    all.sort_by_key(|&(id, body, _)| (is_own(world, body), id));
    let kept = &world.resource::<Defs>().bodies.kept;
    all.into_iter().find_map(|(body, who, at)| {
        let own = allegiance_of(world, who).is_player();
        let free = |item: Entity| {
            world.get::<ReservedFor>(item).is_none() && world.get::<LeftAlone>(item).is_none()
        };
        let basic =
            |at: &Location| matches!(at, Location::Worn(slot) if own && kept.contains(slot));
        let mut has = carried(world, who).into_iter();
        let it = has.find(|c| !basic(&c.at) && free(c.item) && wanted(c.item))?;
        let item = world.get::<PersistId>(it.item)?.0;
        Some(JobKind::TakeOff { body, item, at })
    })
}

/// `who` took `item` off a body: they lay it down there, for whoever wants
/// it.
pub(super) fn taken_off(world: &mut World, who: Entity, item: u64) {
    if let Some(it) = find_by_id(world, who, item).filter(|_| !is_dead(world, who)) {
        let _ = rules::drop_item(world, who, it.item, u16::MAX);
    }
    world.entity_mut(who).remove::<JobAssignment>();
}
