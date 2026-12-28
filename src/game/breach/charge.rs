//! Breaching charges (`charge` in `items.ron`): stuck on a shut tile from
//! beside it, they beep for a while and go off. The tile they are on breaks,
//! and only that one; the blast ([`explode_at`]) and a burst of hot gas go in
//! on the far side.
//!
//! The gas is let into the air there and that is all: how it spreads, burns
//! lungs, sets things alight or is sucked out through the hole is the
//! atmosphere's doing.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{heard, is_shut, kind_of, way_to};
use crate::game::activity::other::breached;
use crate::game::atmosphere::{holds_air, STANDARD_AMOUNT};
use crate::game::attack::Attack;
use crate::game::defs::{ChargeDef, Defs, HotGas, Sound};
use crate::game::equipment::{carried, stock};
use crate::game::fire::explode_at;
use crate::game::grid::Grids;
use crate::game::medical::DamageKind;
use crate::game::orders::take_commands;
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::spawn_with_id;
use crate::game::structure_damage::hit_tile;
use crate::game::workplace::level_of;
use crate::game::world::{PersistId, PlayerCommand, Position};

/// A charge stuck on the tile of its `Position`, about to go off. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmedCharge {
    /// The item kind it was.
    pub item: u16,
    /// Which way it blows, in its grid's frame: away from who planted it.
    pub push: (i8, i8),
    /// Ticks until it goes off.
    pub left: u16,
}

/// What `item` does as a charge, if it is one.
pub fn def_of(world: &World, item: Entity) -> Option<ChargeDef> {
    world.resource::<Defs>().item(kind_of(world, item))?.charge
}

/// What `charge` does to the tile it is on.
pub(super) fn breach(charge: ChargeDef) -> Attack {
    Attack {
        demolition_pct: charge.breach.1,
        ..Attack::new(charge.breach.0, DamageKind::Brute)
    }
}

/// The charge on the tile at `at`, if there is one.
pub fn on(world: &World, at: Position) -> Option<ArmedCharge> {
    let mut all = read::with::<ArmedCharge>(world);
    let found = all.find(|(e, _)| e.get::<Position>() == Some(&at));
    found.map(|(_, charge)| *charge)
}

/// Breach system: each actor's `PlantCharge`, then a tick of every armed
/// charge, by `PersistId`.
pub fn breach_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::PlantCharge { .. }));
    let mut armed: Vec<(u64, Entity)> = read::with::<ArmedCharge>(world)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    if orders.is_empty() && armed.is_empty() {
        return;
    }
    armed.sort_unstable();
    with_grids(world, |world, grids| {
        for (_, charge) in armed {
            tick(world, grids, charge);
        }
        for order in orders {
            if let PlayerCommand::PlantCharge { at } = order.command {
                plant(world, grids, order.actor, at);
            }
        }
    });
}

/// `who` sticks a charge they carry on the shut tile at `at` beside them. No
/// more than one goes on a tile.
fn plant(world: &mut World, grids: &Grids, who: Entity, at: Position) -> Option<()> {
    let is_charge = |item: Entity| def_of(world, item).is_some();
    let held = carried::active_stack(world, who).filter(|&item| is_charge(item));
    let mut all = carried::carried(world, who).into_iter().map(|c| c.item);
    let item = held.or_else(|| all.find(|&item| is_charge(item)))?;
    let here = *world.get::<Position>(who)?;
    let (dx, dy) = way_to(grids, at, here)?;
    if !is_shut(world.resource::<Defs>(), grids, at) || on(world, at).is_some() {
        return None;
    }
    let armed = ArmedCharge {
        item: kind_of(world, item),
        push: (-dx, -dy),
        left: def_of(world, item)?.fuse_ticks,
    };
    stock::use_one(world, who, item).ok()?;
    spawn_with_id(world, (at, armed));
    heard(world, grids, who, Sound::ChargeBeep, at);
    Some(())
}

/// A tick of the armed `charge`: at the last it goes off.
fn tick(world: &mut World, grids: &mut Grids, charge: Entity) {
    let Some(mut armed) = world.get_mut::<ArmedCharge>(charge) else {
        return;
    };
    armed.left = armed.left.saturating_sub(1);
    let armed = *armed;
    if armed.left > 0 {
        return;
    }
    let at = world.get::<Position>(charge).copied();
    world.despawn(charge);
    let def = world.resource::<Defs>().item(armed.item);
    if let (Some(at), Some(def)) = (at, def.and_then(|d| d.charge)) {
        go_off(world, grids, at, (armed.push, def));
    }
}

/// A charge on `at` goes off, blowing in `push`.
fn go_off(world: &mut World, grids: &mut Grids, at: Position, (push, def): ((i8, i8), ChargeDef)) {
    let _ = hit_tile(world, grids, at, breach(def));
    let open = |p: &Position| level_of(grids, *p).is_some_and(|l| !l.is_blocked(p.x, p.y));
    let beyond = || {
        let x = at.x.checked_add_signed(push.0.into())?;
        let y = at.y.checked_add_signed(push.1.into())?;
        Some(at.with_xy(x, y))
    };
    // With something solid behind it, all of it stays in the hole.
    let into = beyond().filter(open).unwrap_or(at);
    explode_at(world, grids, into, def.blast);
    let_out(grids, into, def.gas);
    shove(world, grids, into, &def);
    breached(world, grids, at);
}

/// Where a blast throws people and loose things about, once explosions have
/// a force of their own: that belongs to [`explode_at`], for every explosion
/// alike, and this goes then. Does nothing on purpose.
fn shove(_world: &mut World, _grids: &mut Grids, _at: Position, _charge: &ChargeDef) {}

/// Let `gas` out at `at`, into the air there.
pub(crate) fn let_out(grids: &mut Grids, at: Position, gas: HotGas) {
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    if !holds_air(&level.tile_map, at.x, at.y) {
        return;
    }
    let added = level.atmos.add_gas(at.x, at.y, gas.gas, gas.amount);
    // It came in as warm as the tile: the rest of its warmth.
    let warmer = gas
        .temperature
        .saturating_sub(level.atmos.mix(at.x, at.y).temperature);
    let heat = u64::from(added) * u64::from(warmer) / u64::from(STANDARD_AMOUNT);
    let heat = u32::try_from(heat).unwrap_or(u32::MAX);
    level.atmos.add_heat(at.x, at.y, heat);
}
