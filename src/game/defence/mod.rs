//! The alarm, and who is under arms (`docs/design/alarm.md`).
//!
//! While the [`Alarm`] is on, the player's people leave their work: those
//! who can fight ([`is_fighter`]) fetch a gun, ammunition and armour
//! ([`crate::game::jobs::arms`]) and go for whatever enemy is aboard, the
//! others shelter by the bunks ([`stand_to`]). Fires and the hurt are still
//! seen to. Shooting and hiding from an enemy in sight is the combat AI's
//! ([`crate::game::ai::combat`]), alarm or not.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::ai::encounter::{has_had_enough, is_arming};
use crate::game::ai::foes::{any_hostile, everyone, sees, Fighter};
use crate::game::allegiance::allegiance_of;
use crate::game::defs::{Defs, Skill};
use crate::game::grid::Grids;
use crate::game::guns::{ammo, stance};
use crate::game::pathfinding::find_nearest_across;
use crate::game::pawn_orders::{beside, path_to};
use crate::game::routine::REPLAN_DELAY_TICKS;
use crate::game::schedule::TickCount;
use crate::game::skills::Skills;
use crate::game::spacing::is_taken;
use crate::game::systems::flee::{may_search, wait_to_search, FLEE_RETRY_TICKS, FLEE_SEARCH_NODES};
use crate::game::workplace::level_of;
use crate::game::world::{Path, PersistId, Position, TileKind};

/// Whether the player raised the alarm. Saved.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Alarm(pub bool);

/// Someone who took up arms, for the alarm or because they were told to.
/// Saved.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnderArms {
    /// What they fetched, by `PersistId`: put away again after.
    pub taken: Vec<u64>,
    /// Told to: they stay armed when the alarm is over.
    pub told: bool,
    /// They have all there was to get.
    pub fitted: bool,
    /// They put it all away.
    pub stand_down: bool,
}

pub fn alarm(world: &World) -> bool {
    world.get_resource::<Alarm>().is_some_and(|a| a.0)
}

/// Whether `who` has a gun in hand they can shoot.
pub fn is_armed(world: &World, who: Entity) -> bool {
    stance::shooter_in_hand(world, who).is_some_and(|gun| ammo::has_ammo_for(world, who, gun))
}

/// Whether `who` fights when the alarm goes: skilled enough in it, or with a
/// gun in hand anyway.
pub fn is_fighter(world: &World, who: Entity) -> bool {
    let least = world.resource::<Defs>().handling.alarm.fighter_level;
    let level = world
        .get::<Skills>(who)
        .map_or(0, |s| s.level(Skill::Combat));
    level >= least || stance::shooter_in_hand(world, who).is_some()
}

/// Whether `who` should be getting arms now.
pub fn wants_arms(world: &World, who: Entity) -> bool {
    let under = world.get::<UnderArms>(who);
    if under.is_some_and(|u| u.stand_down) {
        return false;
    }
    let alarmed = alarm(world) && is_fighter(world, who) && !has_had_enough(world, who);
    let called =
        under.is_some_and(|u| u.told) || alarmed || (!alarm(world) && is_arming(world, who));
    called && !(under.is_some_and(|u| u.fitted) && is_armed(world, who))
}

/// What `who` does while the alarm is on, with no orders and no job: the
/// armed go for the nearest enemy aboard the player's grids and else wait
/// where they are, the others shelter. Returns whether it is on for them, so
/// their routine stays out of it.
pub(crate) fn stand_to(world: &mut World, grids: &Grids, who: Entity) -> bool {
    if !alarm(world) || !allegiance_of(world, who).is_player() {
        return false;
    }
    let all = everyone(world);
    let foes: Vec<Fighter> = match any_hostile(&all) {
        true => all.iter().copied().filter(|f| is_foe(grids, f)).collect(),
        false => Vec::new(),
    };
    if is_armed(world, who) && !has_had_enough(world, who) {
        close_in(world, grids, who, &foes);
    } else {
        shelter(world, grids, who, &foes);
    }
    true
}

/// Whether `f` is an enemy aboard one of the player's grids.
fn is_foe(grids: &Grids, f: &Fighter) -> bool {
    grids
        .get(f.at.grid)
        .is_some_and(|g| g.owner.is_player() && g.owner.is_hostile_to(f.side))
}

/// Head for the nearest of `foes`, planned again now and then as they move.
fn close_in(world: &mut World, grids: &Grids, who: Entity, foes: &[Fighter]) {
    if foes.is_empty() {
        return set_path(world, who, Vec::new());
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let id = world.get::<PersistId>(who).map_or(0, |p| p.0);
    if !(tick + id).is_multiple_of(u64::from(REPLAN_DELAY_TICKS)) {
        return;
    }
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    let defs = world.resource::<Defs>();
    let ways = foes
        .iter()
        .filter_map(|f| path_to(defs, grids, here, f.at, false));
    let way = ways.min_by_key(Vec::len);
    set_path(world, who, way.unwrap_or_default());
}

/// Head for a free place beside a bunk that none of `foes` can see, and stay
/// there.
fn shelter(world: &mut World, grids: &Grids, who: Entity, foes: &[Fighter]) {
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    let good = |world: &World, at: Position| {
        let defs = world.resource::<Defs>();
        let range = defs.handling.ai.sight_tiles;
        is_by_bunk(grids, at)
            && !is_taken(world, who, at)
            && !foes.iter().any(|f| sees(defs, grids, f.at, at, range))
    };
    if good(world, here) {
        return set_path(world, who, Vec::new());
    }
    let end = world.get::<Path>(who).and_then(|p| p.0.last().copied());
    if end.is_some_and(|end| good(world, end)) || !may_search(world, who) {
        return;
    }
    let defs = world.resource::<Defs>();
    let way = find_nearest_across(grids, defs, here, FLEE_SEARCH_NODES * 4, |at| {
        good(world, at)
    });
    if way.is_none() {
        wait_to_search(world, who, FLEE_RETRY_TICKS);
    }
    set_path(world, who, way.unwrap_or_default());
}

/// Whether `at` is beside a bunk on one of the player's grids.
fn is_by_bunk(grids: &Grids, at: Position) -> bool {
    let ours = grids.get(at.grid).is_some_and(|g| g.owner.is_player());
    let bunk = |p: Position| {
        level_of(grids, p).and_then(|l| l.tile_map.tile(p.x, p.y)) == Some(TileKind::Bunk)
    };
    ours && beside(at).any(|(side, _)| bunk(side))
}

fn set_path(world: &mut World, who: Entity, way: Vec<Position>) {
    if let Some(mut path) = world.get_mut::<Path>(who) {
        path.0 = way;
    }
}

#[cfg(test)]
mod tests;
