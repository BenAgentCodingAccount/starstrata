//! Survivors: people left at a distress beacon. They wait, nobody's, till one
//! of the player's comes to them, and then they join the crew. It is never a
//! trap. How many there are and how they are found is in `sectors.ron`
//! (`survivors`).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::activity::other as news;
use crate::game::ai::foes::sees;
use crate::game::allegiance::{allegiance_of, Allegiance};
use crate::game::defs::{Defs, Who};
use crate::game::equipment::outfit::dress;
use crate::game::grid::{GridOwner, Grids};
use crate::game::medical::{is_downed, Body, BodyPart, DamageKind};
use crate::game::mood;
use crate::game::people::people;
use crate::game::rng::SimRng;
use crate::game::routine::{CrewRole as Role, Phase, RoutineDef};
use crate::game::schedule::with_grids;
use crate::game::sector::{SectorMap, SiteKind};
use crate::game::test_room::Crew;
use crate::game::world::{
    CrewRole, Heading, MoveSpeed, OpenedDoor, Path, PersistId, Position, Routine, StepCooldown,
};

/// Somebody of any trade at `at`, hungry and hurt, waiting to be found.
pub(crate) fn leave(world: &mut World, at: Position, rng: &mut SimRng) -> Entity {
    let def = world.resource::<Defs>().sectors.survivors;
    let mut pick = |n: usize| rng.range(0, n as u32 - 1) as usize;
    let role = Role::ALL[pick(Role::ALL.len())];
    let part = BodyPart::ALL[pick(BodyPart::ALL.len())];
    let medical = &world.resource::<Defs>().medical;
    let mut body = Body::whole(medical.blood_type_at(rng.range(0, 999)));
    body.hunger = def.hunger;
    body.hurt(medical, DamageKind::Brute, Some(part), def.hurt);
    let who = crate::game::spawn_with_id(
        world,
        (
            at,
            Allegiance(GridOwner::Neutral),
            CrewRole(role),
            body,
            Path(Vec::new()),
            MoveSpeed::CREW,
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
        ),
    );
    dress(world, who, Who::Crew, Some(role));
    crate::game::skills::give(world, who, Who::Crew, Some(role));
    who
}

/// Whoever waits and is found joins the player's crew.
pub fn join_system(world: &mut World) {
    let mut waiting: Vec<(u64, Entity, Position)> = Vec::new();
    let mut ours: Vec<Position> = Vec::new();
    for person in people(world) {
        let (Some(&at), Some(id)) = (person.get::<Position>(), person.get::<PersistId>()) else {
            continue;
        };
        match allegiance_of(world, person.id()) {
            GridOwner::Neutral => waiting.push((id.0, person.id(), at)),
            GridOwner::Player if !is_downed(world, person.id()) => ours.push(at),
            _ => {}
        }
    }
    if waiting.is_empty() {
        return;
    }
    waiting.sort_unstable_by_key(|&(id, ..)| id);
    with_grids(world, |world, grids| {
        waiting.retain(|&(.., at)| is_beacon(world, grids, at));
        for (_, who, at) in waiting {
            let dead = world.get::<Body>(who).is_none_or(|b| b.dead);
            if !dead && is_found(world, grids, &ours, at) {
                join(world, who);
                news::joined(world, who);
                mood::everyone_remembers(world, mood::Cause::Joined, Some(who));
                settle(world, grids, at);
            }
        }
    });
}

/// Whether `at` is at a distress beacon: only there does anyone wait.
fn is_beacon(world: &World, grids: &Grids, at: Position) -> bool {
    let site = world.resource::<SectorMap>().get(grids.sector_of(at.grid));
    site.is_some_and(|s| s.kind == SiteKind::DistressBeacon)
}

/// Whether any of `ours` is near enough to somebody at `at` and sees them.
fn is_found(world: &World, grids: &Grids, ours: &[Position], at: Position) -> bool {
    let defs = world.resource::<Defs>();
    let reach = defs.sectors.survivors.reach;
    ours.iter().any(|&us| sees(defs, grids, us, at, reach))
}

/// The first routine for `role` on the station the crew keep theirs on.
fn routine_for(world: &World, role: Option<Role>) -> u8 {
    let routines = &world.resource::<Defs>().routines;
    let kept = crate::game::read::with::<Routine>(world)
        .filter_map(|(_, r)| routines.get(usize::from(r.def_index)))
        .map(|r| r.station)
        .next();
    let fits = |r: &RoutineDef| Some(r.role) == role && kept.is_none_or(|s| s == r.station);
    routines.iter().position(fits).unwrap_or(0) as u8
}

/// `who` is one of the crew from now on, with the first routine there is for
/// their trade and the hours the fewest keep. (So is anyone else still
/// without hours.)
fn join(world: &mut World, who: Entity) {
    let role = world.get::<CrewRole>(who).map(|r| r.0);
    let routine = Routine {
        def_index: routine_for(world, role),
        phase: Phase::Work,
        idle_ticks_left: 0,
        replan_ticks_left: 0,
    };
    world
        .entity_mut(who)
        .insert((Crew, Allegiance(GridOwner::Player), routine));
    crate::game::clock::give_schedules(world);
    crate::game::traits::give_traits(world);
}

/// With nobody left waiting at the beacon at `at`, it has done its work.
fn settle(world: &mut World, grids: &Grids, at: Position) {
    let sector = grids.sector_of(at.grid);
    let left = people(world)
        .filter(|e| allegiance_of(world, e.id()) == GridOwner::Neutral)
        .filter_map(|e| e.get::<Position>())
        .any(|p| grids.sector_of(p.grid) == sector);
    let mut map = world.resource_mut::<SectorMap>();
    let site = map.get_mut(sector);
    if let Some(site) = site.filter(|s| !left && s.kind == SiteKind::DistressBeacon) {
        site.cleared = true;
    }
}

#[cfg(test)]
mod tests;
