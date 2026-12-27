//! What a person's worn gear does for their body: a pressure seal, cold
//! and heat protection, a breath mask and a tank to breathe from
//! (`docs/design/medical.md`, decisions 9 and 10).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::exposure::{dressed, exposure};
use super::Body;
use crate::game::atmosphere::{Gas, GasMix};
use crate::game::defs::{Defs, ItemDef};
use crate::game::equipment::carried::contents;
use crate::game::equipment::{EquipSlot, Equipment, StorageUnit};
use crate::game::grid::Grids;
use crate::game::read;
use crate::game::schedule::TickCount;
use crate::game::spacewalk::drift::Drifting;
use crate::game::storage;
use crate::game::world::{Item, Position};

/// The gas left in a tank. A tank item without one is full (its kind's
/// `gas_capacity` of air at 20 °C): it gets one on its first breath.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GasTank(pub GasMix);

/// On someone whose helmet's visor stands open: they breathe the air round
/// them and the helmet seals nothing, though they wear it. Without this it
/// is shut, as every helmet put on is. Only the possessed open theirs.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisorOpen;

/// What a person's worn gear does for them now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Worn {
    /// A worn head item and outer suit both seal: vacuum can't reach them.
    pub sealed: bool,
    /// Percent of cold burn kept out (worn items added, to 100).
    pub cold_pct: u32,
    /// Percent of heat burn kept out.
    pub heat_pct: u32,
    /// They wear a helmet that seals, its visor open.
    pub visor_open: bool,
    /// A worn mask or head item lets them breathe from a tank. The hose is
    /// the helmet's where there is one: not with its visor open.
    pub breath_mask: bool,
    /// The tank they would breathe from: on the back, else in suit storage.
    pub tank: Option<Entity>,
}

/// The item kind of `item`.
fn kind<'a>(world: &World, defs: &'a Defs, item: Entity) -> Option<&'a ItemDef> {
    defs.item(world.get::<Item>(item)?.item_type_id)
}

/// What `who` wears does for them (nothing when they wear nothing).
pub fn worn(world: &World, who: Entity) -> Worn {
    let Some(equipment) = world.get::<Equipment>(who) else {
        return Worn::default();
    };
    let defs = world.resource::<Defs>();
    let def = |slot| equipment.get(slot).and_then(|e| kind(world, defs, e));
    let seals = |slot| def(slot).is_some_and(|d| d.protection.seals);
    let visor_open = world.get::<VisorOpen>(who).is_some() && seals(EquipSlot::Head);
    let mask = |slot| def(slot).is_some_and(|d| d.protection.breath_mask);
    let mut worn = Worn {
        sealed: seals(EquipSlot::Head) && seals(EquipSlot::OuterSuit) && !visor_open,
        visor_open,
        breath_mask: !visor_open && (mask(EquipSlot::Mask) || mask(EquipSlot::Head)),
        tank: [EquipSlot::Back, EquipSlot::SuitStorage]
            .into_iter()
            .filter_map(|s| equipment.get(s))
            .find(|&e| kind(world, defs, e).is_some_and(|d| d.gas_capacity > 0)),
        ..Worn::default()
    };
    for (slot, item) in equipment.filled() {
        if matches!(slot, EquipSlot::LeftHand | EquipSlot::RightHand) {
            continue;
        }
        if let Some(d) = kind(world, defs, item) {
            worn.cold_pct += u32::from(d.protection.cold_pct);
            worn.heat_pct += u32::from(d.protection.heat_pct);
        }
    }
    worn.cold_pct = worn.cold_pct.min(100);
    worn.heat_pct = worn.heat_pct.min(100);
    worn
}

/// Shut the visor of `who`, if it stands open. Where there is no good breath
/// round them, their tank opens with it. Returns whether it stood open.
pub fn shut_visor(world: &mut World, grids: &Grids, who: Entity) -> bool {
    if world.entity_mut(who).take::<VisorOpen>().is_none() {
        return false;
    }
    let Some(body) = world.get::<Body>(who).cloned() else {
        return true;
    };
    let air = exposure(world, grids, who, &body);
    let bad = !air.breath_ok || air.hypercapnia;
    if bad && !body.dead && dressed(world, who).tank.is_some() {
        if let Some(mut body) = world.get_mut::<Body>(who) {
            body.internals = true;
        }
    }
    true
}

/// Open the visor of `who`: their tank shuts, and their suit's thrusters go
/// off. Nothing without a helmet that seals.
pub fn open_visor(world: &mut World, who: Entity) -> bool {
    world.entity_mut(who).insert(VisorOpen);
    if !worn(world, who).visor_open {
        world.entity_mut(who).remove::<VisorOpen>();
        return false;
    }
    if let Some(mut body) = world.get_mut::<Body>(who) {
        body.internals = false;
    }
    if let Some(mut body) = world.get_mut::<Drifting>(who) {
        body.rcs_armed = false;
    }
    true
}

/// The gas in `tank` now: its `GasTank`, or full (of oxygen).
pub fn tank_gas(world: &World, tank: Entity) -> GasMix {
    if let Some(GasTank(mix)) = world.get::<GasTank>(tank) {
        return *mix;
    }
    let capacity = kind(world, world.resource::<Defs>(), tank).map_or(0, |d| d.gas_capacity);
    let mut mix = GasMix::standard();
    mix.amounts = [0; crate::game::atmosphere::GAS_COUNT];
    mix.amounts[crate::game::atmosphere::Gas::O2.index()] = capacity;
    mix
}

/// Every how many ticks tanks are filled, that many ticks' worth at once.
const FILL_EVERY: u64 = 10;

/// Tank filling: every gas tank in the storage of a powered tile with a
/// `tank_fill` (the oxygen generator) gains oxygen, up to its capacity.
/// Runs on this tick's power.
pub fn fill_tanks_system(world: &mut World) {
    if !(world.resource::<TickCount>().0 + 1).is_multiple_of(FILL_EVERY) {
        return;
    }
    // Each tank is filled on its own, so the order can't matter.
    let filling: Vec<(Entity, u32)> = read::with::<StorageUnit>(world)
        .filter_map(|(e, _)| {
            let fill = storage::unit_def(world, e.id()).map_or(0, |t| t.tank_fill);
            let at = *e.get::<Position>()?;
            let level = world.resource::<Grids>().get(at.grid)?.level(at.z)?;
            let powered = level.power.powered.binary_search(&at.xy()).is_ok();
            (fill > 0 && powered).then_some((e.id(), fill))
        })
        .flat_map(|(unit, fill)| contents(world, unit).iter().map(move |&item| (item, fill)))
        .collect();
    for (tank, fill) in filling {
        fill_tank(world, tank, fill.saturating_mul(FILL_EVERY as u32));
    }
}

/// Put up to `amount` of oxygen into `tank`, as much as there is room for.
fn fill_tank(world: &mut World, tank: Entity, amount: u32) {
    let capacity = kind(world, world.resource::<Defs>(), tank).map_or(0, |d| d.gas_capacity);
    let mut mix = tank_gas(world, tank);
    let room = u64::from(capacity).saturating_sub(mix.total());
    if room > 0 {
        mix.amounts[Gas::O2.index()] += amount.min(u32::try_from(room).unwrap_or(u32::MAX));
        world.entity_mut(tank).insert(GasTank(mix));
    }
}

/// Take `amount` of gas from `tank`, gas by gas in order. Whether it had
/// any to give.
pub fn take_breath(world: &mut World, tank: Entity, amount: u32) -> bool {
    let mut mix = tank_gas(world, tank);
    if mix.total() == 0 {
        return false;
    }
    let mut left = amount;
    for a in mix.amounts.iter_mut() {
        let taken = (*a).min(left);
        *a -= taken;
        left -= taken;
    }
    world.entity_mut(tank).insert(GasTank(mix));
    true
}
