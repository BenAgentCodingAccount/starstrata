//! When the next raid comes, from where, and how many are in it. The hostile
//! outposts on the system map send them: those near home, and with all of
//! them cleared the ones farther off, much more seldom. How
//! near the next one is ([`Raids::menace`]) grows by itself, faster the more
//! the player owns and the more of their radar pings the outposts hear.
//! Between raids there is a rest, and none at all at the start of a game.
//! Everything here is in `threats.ron` `menace`.

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{launch, Aim, Raids};
use crate::game::activity::other as news;
use crate::game::ai::raiders::RAIDER_FACTION;
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::grid::{GridId, GridOwner, Grids};
use crate::game::medical::is_downed;
use crate::game::people::people;
use crate::game::rng::SimRng;
use crate::game::schedule::TickCount;
use crate::game::sector::{SectorId, SectorMap, SectorSite, SiteKind};
use crate::game::sensors::warning;
use crate::game::world::Position;
use crate::game::worth::wealth;

/// Raiders on their way across the system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coming {
    /// The outpost they are from.
    pub from: SectorId,
    pub aim: Aim,
    pub people: u16,
    /// Ticks until they are here.
    pub left: u32,
    /// Whether the player's sensors have seen them.
    pub seen: bool,
}

/// How often what the player has is counted, in ticks: a minute.
const COUNT_EVERY: u64 = 600;

/// An outpost somebody of the player's is at, with none of its raiders
/// standing, is cleared: it is nobody's now, and sends no more.
pub(super) fn clear_outposts(world: &mut World, grids: &mut Grids) {
    let held = |s: &&SectorSite| s.kind == SiteKind::HostileOutpost && s.visited && !s.cleared;
    let sites = world.resource::<SectorMap>().sites.iter();
    let held: Vec<SectorId> = sites.filter(held).map(|s| s.id).collect();
    for id in held {
        let mut ours = false;
        let mut theirs = false;
        for person in people(world) {
            let at = person.get::<Position>();
            if at.is_none_or(|at| grids.sector_of(at.grid) != id) {
                continue;
            }
            match allegiance_of(world, person.id()).is_player() {
                true => ours = true,
                false => theirs |= !is_downed(world, person.id()),
            }
        }
        if !ours || theirs {
            continue;
        }
        for grid in grids.iter_mut() {
            if grid.sector == id && grid.owner == RAIDER_FACTION {
                grid.owner = GridOwner::Neutral;
            }
        }
        if let Some(site) = world.resource_mut::<SectorMap>().get_mut(id) {
            site.cleared = true;
        }
        news::outpost_cleared(world, id);
    }
}

/// A tick of it: one on its way comes nearer, else the menace grows, once a
/// minute.
pub(super) fn brew(world: &mut World, grids: &mut Grids) {
    let Some(raids) = world.get_resource::<Raids>() else {
        return;
    };
    if raids.coming.is_some() {
        return come(world, grids);
    }
    if !raids.here.is_empty() {
        return;
    }
    if raids.rest > 0 {
        world.resource_mut::<Raids>().rest -= 1;
        return;
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if (tick + 1).is_multiple_of(COUNT_EVERY) {
        grow(world, grids, tick);
    }
}

/// A tick of [`brew`] and the clock, and nothing else.
#[cfg(test)]
pub(super) fn brew_alone(engine: &mut crate::game::GameEngine) {
    crate::game::schedule::with_grids(&mut engine.ecs, brew);
    engine.ecs.resource_mut::<TickCount>().0 += 1;
}

/// A minute's menace; at enough of it, a raid sets out.
fn grow(world: &mut World, grids: &Grids, tick: u64) {
    let def = world.resource::<Defs>().threats.menace;
    let (from, near) = outposts(world);
    let heard: u64 = from.iter().map(|o| u64::from(o.1)).sum();
    let wealth = wealth(world, grids);
    let mut raids = world.resource_mut::<Raids>();
    let pings = heard.saturating_sub(raids.heard) * u64::from(def.per_ping) / 100;
    raids.heard = heard;
    let more = u64::from(def.each_minute) + wealth / u64::from(def.wealth_per_point) + pings;
    let more = match near {
        true => more,
        false => (more * u64::from(def.far_percent) / 100).max(1),
    };
    let more = u32::try_from(more).unwrap_or(u32::MAX);
    raids.menace = raids.menace.saturating_add(more).min(def.needed);
    if raids.menace >= def.needed
        && tick >= u64::from(def.calm_ticks)
        && target(world, grids).is_some()
    {
        set_out(world, wealth);
    }
}

/// The hostile outposts raids come from, how much each has heard, and
/// whether they are near: those by the home planet or its moons, and with
/// all of them cleared the ones farther off.
fn outposts(world: &World) -> (Vec<(SectorId, u32)>, bool) {
    let map = world.resource::<SectorMap>();
    let held = |s: &&SectorSite| s.kind == SiteKind::HostileOutpost && !s.cleared;
    let (near, far): (Vec<_>, Vec<_>) = map
        .sites
        .iter()
        .filter(held)
        .partition(|s| map.is_near_home(s));
    let of = |sites: Vec<&SectorSite>| sites.iter().map(|s| (s.id, s.hostile_exposure)).collect();
    match near.is_empty() {
        true => (of(far), false),
        false => (of(near), true),
    }
}

/// A raid sets out from one of the outposts, likelier from one that heard
/// more.
fn set_out(world: &mut World, wealth: u64) {
    let def = world.resource::<Defs>().threats.menace;
    let (from, _) = outposts(world);
    let weight = |heard: u32| 100 + heard.min(10_000);
    let all: u32 = from.iter().map(|o| weight(o.1)).sum();
    if all == 0 {
        return;
    }
    let mut rng = world.resource_mut::<SimRng>();
    let mut at = rng.range(1, all);
    let chosen = from.iter().find(|o| {
        let here = at <= weight(o.1);
        at = at.saturating_sub(weight(o.1));
        here
    });
    let Some(&(from, heard)) = chosen else {
        return;
    };
    let kill = heard >= def.annoyed_at && rng.range(1, 100) <= def.kill_percent;
    let aim = if kill { Aim::Kill } else { Aim::Rob };
    let more = wealth / u64::from(def.wealth_per_raider);
    let people = u64::from(def.people.0) + more;
    let people = people.min(u64::from(def.people.1)) as u16;
    let mut raids = world.resource_mut::<Raids>();
    raids.menace = 0;
    raids.coming = Some(Coming {
        from,
        aim,
        people,
        left: def.travel_ticks,
        seen: false,
    });
}

/// The raid on its way is a tick nearer. The sensors see it, the better they
/// are the sooner; then it is here.
fn come(world: &mut World, grids: &mut Grids) {
    let Some(coming) = world.resource::<Raids>().coming.clone() else {
        return;
    };
    let left = coming.left.saturating_sub(1);
    let near = !coming.seen && left <= warning(world, grids, SectorId::HOME);
    {
        let mut raids = world.resource_mut::<Raids>();
        if let Some(c) = raids.coming.as_mut() {
            c.left = left;
            c.seen |= near;
        }
        if left == 0 {
            raids.coming = None;
        }
    }
    if near && left > 0 {
        news::raid_seen(world, coming.from, left);
    }
    if left == 0 {
        // With no way in, or nobody there, they turn back.
        if let Some(target) = target(world, grids) {
            launch(
                world,
                grids,
                target,
                (Some(coming.from), coming.aim, coming.people),
            );
        }
    }
}

/// The station others come to, raiders and traders: the player's first in the home sector that
/// doesn't fly, with somebody aboard.
pub(crate) fn target(world: &World, grids: &Grids) -> Option<GridId> {
    let ours: Vec<GridId> = people(world)
        .filter(|e| allegiance_of(world, e.id()).is_player())
        .filter_map(|e| e.get::<Position>().map(|at| grids.docks.root(at.grid)))
        .collect();
    grids
        .in_sector(SectorId::HOME)
        .find(|g| g.owner.is_player() && g.anchored && ours.contains(&grids.docks.root(g.id)))
        .map(|g| g.id)
}

/// The outpost at `from` remembers its people were beaten.
pub(super) fn grudge(world: &mut World, from: Option<SectorId>) {
    let more = world.resource::<Defs>().threats.menace.grudge;
    let site = from.and_then(|id| world.resource_mut::<SectorMap>().into_inner().get_mut(id));
    if let Some(site) = site {
        site.hostile_exposure = site.hostile_exposure.saturating_add(more);
    }
}
