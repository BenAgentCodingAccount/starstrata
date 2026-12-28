//! The combat AI's tick: for everyone alive nobody possesses, in
//! `PersistId` order, when two sides that fight are about.
//!
//! - Someone who sees an enemy ([`foes_in_sight`]) and has a gun in hand
//!   with ammunition ([`ammo::has_ammo_for`]) stops and shoots the
//!   nearest they can without hitting a friend, stepping aside for a
//!   clear shot if they must ([`fight`]); a faction's unarmed close in anyway.
//! - The player's people make up their minds about an enemy
//!   ([`encounter`]): fight, back off or panic.
//! - A faction's people who see no enemy close in ([`advance`]).
//! - Raiders ([`crate::game::raid`]) who came to rob shoot only at the armed
//!   and else go for loot; on their way out they run.
//! - Orders come first: someone with orders is never moved, and shoots
//!   back only while standing still with a gun (or strikes whoever is beside
//!   them, [`crate::game::melee`], as everyone does who can't shoot); someone sent after an enemy
//!   ([`PawnOrder::Attack`](crate::game::pawn_orders::PawnOrder)) goes for that one.
//!
//! Anyone it moves, stops or keeps shooting is [`Engaged`] for the tick,
//! so `crew_plan_system`, which runs next, leaves them to it (no job, no
//! routine). Runs after the gun systems: what it fires goes off next tick.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::world::World;

use super::advance::advance;
use super::angle::fight;
use super::encounter::{self, danger};
use super::foes::{any_hostile, everyone, foes_in_sight, Fighter};
use super::hide::hide;
use crate::game::defence::is_armed;
use crate::game::defs::Defs;
use crate::game::engine::PossessedActor;
use crate::game::grid::{GridOwner, Grids};
use crate::game::guns::{ammo, stance};
use crate::game::jobs::arms::draw;
use crate::game::medical::is_downed;
use crate::game::melee::{fight_back, Swing};
use crate::game::mood::breakdown::is_broken;
use crate::game::pawn_orders::{target_of, OrderQueue, PawnOrder};
use crate::game::raid::Role;
use crate::game::schedule::with_grids;
use crate::game::world::Path;

/// Someone the combat AI is moving, holding still or shooting with this
/// tick: `crew_plan_system` gives them no job and no routine. Set anew
/// each tick before anyone reads it, so never saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Engaged {
    /// Whether they have an enemy in sight.
    pub foe_seen: bool,
}

/// Combat AI system: see the module docs. Does nothing (but forget last
/// tick's [`Engaged`]) unless two sides that fight have people about.
pub fn combat_system(world: &mut World) {
    let mut engaged = world.query_filtered::<Entity, With<Engaged>>();
    let last: Vec<Entity> = engaged.iter(world).collect();
    for who in last {
        world.entity_mut(who).remove::<Engaged>();
    }
    let fighters = everyone(world);
    if !any_hostile(&fighters) {
        if danger::anyone(world) {
            encounter::wind_down(world);
        }
        danger::refresh(world, &fighters);
        return;
    }
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    with_grids(world, |world, grids| {
        for me in &fighters {
            if possessed == Some(me.who) || is_downed(world, me.who) {
                continue;
            }
            decide(world, grids, &fighters, me);
        }
    });
    danger::refresh(world, &fighters);
}

/// Whether `who` is breaking in just now, cutter in hand.
fn is_breaching(world: &World, who: Entity) -> bool {
    let queue = world.get::<OrderQueue>(who);
    queue.is_some_and(|q| matches!(q.orders.front(), Some(PawnOrder::Breach { .. })))
}

/// What `me` does this tick.
fn decide(world: &mut World, grids: &Grids, fighters: &[Fighter], me: &Fighter) {
    let defs = world.resource::<Defs>();
    let mut seen: Vec<Fighter> = foes_in_sight(defs, grids, fighters, me)
        .into_iter()
        .copied()
        .collect();
    let role = crate::game::raid::role(world, me.id);
    if matches!(
        role,
        Some(Role::Robber | Role::Leaving { kills: false } | Role::Waiting { kills: false })
    ) {
        // One who hits them with a wrench will do too.
        seen.retain(|foe| is_armed(world, foe.who) || world.get::<Swing>(foe.who).is_some());
    }
    let faction = matches!(me.side, GridOwner::Faction(_));
    if !is_armed(world, me.who) {
        if faction && !is_breaching(world, me.who) {
            draw(world, me.who);
        }
        let panics = encounter::is_panicking(world, me.who) || is_broken(world, me.who);
        if !seen.is_empty() && !panics {
            let foes: Vec<Entity> = seen.iter().map(|f| f.who).collect();
            fight_back(world, grids, me.who, &foes);
        }
    }
    if role == Some(Role::Robber) {
        if seen.is_empty() {
            crate::game::raid::rob(world, grids, me.who, me.id);
            world.entity_mut(me.who).insert(Engaged { foe_seen: false });
            return;
        }
        // Someone shoots back: that comes first.
        world.entity_mut(me.who).remove::<OrderQueue>();
    }
    let ordered = world.get::<OrderQueue>(me.who).is_some();
    if me.side.is_player() && !ordered && !is_broken(world, me.who) {
        // An enemy who is down is no threat; one ordered to may still shoot.
        seen.retain(|foe| !is_downed(world, foe.who));
        return encounter::respond(world, grids, fighters, me, &seen);
    }
    if matches!(role, Some(Role::Leaving { .. } | Role::Waiting { .. })) && !ordered {
        // In the craft already, or not in yet: they only cover the others.
        world.entity_mut(me.who).insert(Engaged { foe_seen: false });
        if is_armed(world, me.who) && !seen.is_empty() {
            fight(world, grids, fighters, me, &seen, false);
        }
        return;
    }
    if seen.is_empty() {
        if faction && !ordered {
            advance(world, grids, fighters, me);
            world.entity_mut(me.who).insert(Engaged { foe_seen: false });
        }
        return;
    }
    let armed = stance::shooter_in_hand(world, me.who)
        .is_some_and(|gun| ammo::has_ammo_for(world, me.who, gun));
    if let Some(target) = target_of(world, me.who) {
        let one: Vec<Fighter> = seen.iter().copied().filter(|f| f.id == target).collect();
        if armed && !one.is_empty() {
            return fight(world, grids, fighters, me, &one, true);
        }
    }
    if ordered {
        let still = world.get::<Path>(me.who).is_none_or(|p| p.0.is_empty());
        if armed && still {
            fight(world, grids, fighters, me, &seen, false);
        }
        return;
    }
    crate::game::jobs::abort(world, me.who);
    world.entity_mut(me.who).insert(Engaged { foe_seen: true });
    if armed {
        fight(world, grids, fighters, me, &seen, true);
    } else if faction {
        advance(world, grids, fighters, me);
    } else {
        // Someone on nobody's side.
        hide(world, grids, me.who, &seen);
    }
}
