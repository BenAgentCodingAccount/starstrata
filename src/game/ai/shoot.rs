//! The AI's aim: at the middle of its target, off by its own error
//! (`handling.ron` `ai`) on top of the gun's spread, and at most once in
//! `shot_every` ticks. It shoots through the `Fire` command, as the
//! player does, so ballistics, armour and spread are the gun's own. A
//! possessed person, aimed by the player, has neither handicap.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::guns::{ammo, stance, Stance};
use crate::game::orders::give_next_tick;
use crate::game::rng::SimRng;
use crate::game::schedule::TickCount;
use crate::game::skills;
use crate::game::trig::rotate;
use crate::game::world::{PersistId, PlayerCommand, Position};

/// What `who`, gun in hand, does about an enemy at `target` this tick:
/// on one of their shooting ticks, shoot if the gun is ready and has a
/// round, else reload. Returns the command given, if any (next tick's, by
/// [`give_next_tick`]).
pub fn engage(world: &mut World, who: Entity, target: Position) -> Option<PlayerCommand> {
    let gun = stance::shooter_in_hand(world, who)?;
    if !shooting_tick(world, who) {
        return None;
    }
    let command = if ammo::can_shoot(world, gun) {
        let ready = world.get::<Stance>(who).is_some_and(|s| s.wait == 0);
        if !ready {
            return None;
        }
        let from = *world.get::<Position>(who)?;
        let error = aim_error(world, who);
        let (x, y) = aim(world, from, target, error);
        PlayerCommand::Fire { x, y }
    } else {
        PlayerCommand::Reload
    };
    give_next_tick(world, who, [command]);
    Some(command)
}

/// Whether `who` may pull the trigger this tick: one tick in
/// `shot_every`, which one picked by their `PersistId`.
pub(super) fn shooting_tick(world: &World, who: Entity) -> bool {
    let every = u64::from(world.resource::<Defs>().handling.ai.shot_every.max(1));
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let id = world.get::<PersistId>(who).map_or(0, |p| p.0);
    (tick + id).is_multiple_of(every)
}

/// How far off `who` aims, in 1/100 degree: `handling.ron`'s `aim_error`
/// divided by their Shooting rate ([`skills::rate`], Combat): a better
/// shot misses by less.
pub fn aim_error(world: &World, who: Entity) -> u32 {
    let base = world.resource::<Defs>().handling.ai.aim_error;
    let rate = skills::rate(world, who, skills::Work::Shooting).max(1);
    base * 100 / rate
}

/// The point the AI aims at, standing at `from`, for someone at `target`:
/// their middle, turned about the shooter by up to `error` either way
/// (two draws, so near the middle more often than not).
pub fn aim(world: &mut World, from: Position, target: Position, error: u32) -> (i64, i64) {
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let muzzle = (middle(from.x), middle(from.y));
    let off = (middle(target.x) - muzzle.0, middle(target.y) - muzzle.1);
    let mut rng = world.resource_mut::<SimRng>();
    let sum = i64::from(rng.range(0, error)) + i64::from(rng.range(0, error));
    let turn = ((sum - i64::from(error)) * 65536 / 36000) as u16;
    let (x, y) = rotate(off.0, off.1, turn);
    (muzzle.0 + x, muzzle.1 + y)
}
