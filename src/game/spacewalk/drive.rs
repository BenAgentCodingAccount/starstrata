//! What someone adrift steers with. Flown as a ship is: thrust along where
//! they head, sideways, and turning.
//!
//! The suit's emergency thrusters blow the tank they breathe from, a lot of
//! it. A jetpack is ready for as a kind of its own; nothing gives one yet.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::drift::Drifting;
use super::is_suited;
use super::push_off::both_ways;
use crate::game::defs::Defs;
use crate::game::medical::exposure::dressed;
use crate::game::medical::gear::{take_breath, VisorOpen};
use crate::game::trig::rotate;

/// What drives someone adrift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveKind {
    /// Nothing: they drift on.
    None,
    /// The suit's thrusters, on the gas of the worn tank.
    EmergencyRcs,
    /// A worn jetpack, on its own fuel. No item is one yet.
    Jetpack,
}

/// What `who` steers with now. A worn jetpack will come before the suit's
/// thrusters here, known by its item's definition in `_defs`.
pub fn active_drive(world: &World, who: Entity, _defs: &Defs) -> DriveKind {
    match world.get::<Drifting>(who) {
        Some(body) if body.rcs_armed && is_suited(world, who) => DriveKind::EmergencyRcs,
        _ => DriveKind::None,
    }
}

/// Switch the suit thrusters of `who` on or off, and say what came of it.
/// They only switch on adrift, in a sealed suit with gas in its tank, and
/// every push off starts with them off.
pub fn arm_rcs(world: &mut World, who: Entity, on: bool) -> &'static str {
    if world.get::<Drifting>(who).is_none() {
        return "Suit thrusters are for drifting free";
    }
    if on && world.get::<VisorOpen>(who).is_some() {
        return "Shut the visor first";
    }
    if on && !is_suited(world, who) {
        return "Suit thrusters need a sealed suit and gas in the tank";
    }
    if let Some(mut body) = world.get_mut::<Drifting>(who) {
        body.rcs_armed = on;
    }
    match on {
        true => "Suit thrusters on: they burn your air",
        false => "Suit thrusters off",
    }
}

/// One burn: `(thrust, strafe, turn)`, each by its sign. Thrust is towards
/// where they head, strafe to their right, turn clockwise. Without a drive,
/// nothing.
pub(super) fn steer(world: &mut World, who: Entity, controls: (i8, i8, i8)) {
    let defs = world.resource::<Defs>();
    let def = defs.spacewalk;
    match active_drive(world, who, defs) {
        DriveKind::None => {}
        DriveKind::EmergencyRcs => {
            let burn = Burn {
                impulse: def.rcs_impulse,
                turn_rate: def.rcs_turn_rate,
            };
            let tank = dressed(world, who).tank;
            let Some((tank, gas)) = tank else { return };
            if gas.total() < u64::from(def.rcs_gas_cost) {
                return;
            }
            if apply(world, who, controls, burn) {
                take_breath(world, tank, def.rcs_gas_cost);
            }
        }
        // A jetpack's fuel and thrust go here.
        DriveKind::Jetpack => {}
    }
}

/// What a drive does in a tick.
struct Burn {
    /// Speed it adds, in 1/65536 tiles a tick.
    impulse: i64,
    /// How fast it turns them, in binary-angle steps a tick.
    turn_rate: i16,
}

/// Change the motion of `who`. Returns whether anything changed: keeping a
/// turn going burns nothing, starting or ending it does.
fn apply(world: &mut World, who: Entity, (thrust, strafe, turn): (i8, i8, i8), burn: Burn) -> bool {
    let Some(mut body) = world.get_mut::<Drifting>(who) else {
        return false;
    };
    let ang_vel = i16::from(turn.signum()) * burn.turn_rate;
    if (thrust, strafe) == (0, 0) && ang_vel == body.ang_vel {
        return false;
    }
    let (x, y) = both_ways(strafe, thrust.signum().wrapping_neg(), burn.impulse);
    let (x, y) = rotate(x, y, body.heading_angle);
    body.vx += x;
    body.vy += y;
    body.ang_vel = ang_vel;
    true
}
