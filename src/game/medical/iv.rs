//! IV drips (`docs/design/medical.md`, decision 12): a blood bag or a
//! bottle hangs on an IV stand ([`hang`]); someone hooks a patient lying
//! beside the stand up to it ([`hook`]), and each tick it drips into them
//! ([`drip_all`], from `medical_system`): a bag's blood is transfused, a
//! bottle's reagents go into the blood. The line comes out when the bag
//! runs dry, is taken off the stand, or the patient gets up or is moved
//! away from it.
//!
//! What hangs on a stand is an item lying on the stand's tile; taking it
//! down is picking it up. A bag keeps what is left in [`BloodLeft`] (none:
//! full), and a hooked-up patient carries an [`IvLine`].

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::medicine::{self, MedicineContents};
use super::{is_lying, Body};
use crate::game::defs::{Defs, MedicineKind};
use crate::game::equipment::carried::find_by_id;
use crate::game::equipment::outside::in_reach;
use crate::game::grid::Grids;
use crate::game::read;
use crate::game::skills::{practise, Amount, Work};
use crate::game::world::{Item, PersistId, Position, TileKind};

/// What is left in a blood bag, in hundredths of a unit. Saved; a bag
/// without one is full.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BloodLeft(pub u32);

/// A patient's IV line: the stand it runs from and the bag (or bottle)
/// on it, by `PersistId`. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IvLine {
    pub stand: Position,
    pub bag: u64,
}

/// Why an IV command did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IvRefusal {
    /// Not a blood bag or a bottle.
    NotHangable,
    /// Not carried, or the stand or patient is out of reach.
    OutOfReach,
    /// The tile is not an IV stand.
    NoStand,
    /// The patient is not lying down.
    NotLying,
    /// No stand with something hanging on it beside the patient.
    NothingHung,
    /// The patient is dead.
    Dead,
}

/// Whether `item` can hang on a stand: a blood bag or a bottle.
fn hangable(world: &World, item: Entity) -> bool {
    let defs = world.resource::<Defs>();
    let def = world
        .get::<Item>(item)
        .and_then(|i| defs.item(i.item_type_id));
    def.is_some_and(|d| {
        d.blood_bag.is_some()
            || d.medicine
                .as_ref()
                .is_some_and(|m| m.kind == MedicineKind::Bottle)
    })
}

/// The blood left in `item`, if it is a blood bag.
pub fn blood_left(world: &World, item: Entity) -> Option<u32> {
    let defs = world.resource::<Defs>();
    let def = world
        .get::<Item>(item)
        .and_then(|i| defs.item(i.item_type_id))?;
    let bag = def.blood_bag?;
    Some(world.get::<BloodLeft>(item).map_or(bag.capacity, |b| b.0))
}

/// Whether an IV stand is at `at`: what lies there hangs on it.
pub(crate) fn is_stand(grids: &Grids, at: Position) -> bool {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| l.tile_map.tile(at.x, at.y))
        == Some(TileKind::IvStand)
}

/// `who` hangs the carried item `item_id` on the IV stand at `stand`
/// within their reach: it is put down on the stand's tile.
pub fn hang(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    item_id: u64,
    stand: Position,
) -> Result<(), IvRefusal> {
    let item = find_by_id(world, who, item_id)
        .map(|c| c.item)
        .ok_or(IvRefusal::OutOfReach)?;
    if !hangable(world, item) {
        return Err(IvRefusal::NotHangable);
    }
    if !is_stand(grids, stand) {
        return Err(IvRefusal::NoStand);
    }
    if !in_reach(world, who, &stand) {
        return Err(IvRefusal::OutOfReach);
    }
    crate::game::equipment::rules::put_down(world, who, item, u16::MAX, stand)
        .map(|_| ())
        .map_err(|_| IvRefusal::OutOfReach)
}

/// What hangs on the stand at `stand`: the hangable item on its tile with
/// the lowest `PersistId`.
fn hung_on(world: &World, stand: Position) -> Option<(u64, Entity)> {
    let mut found: Vec<(u64, Entity)> = read::with::<Position>(world)
        .filter(|(_, p)| **p == stand)
        .filter(|(e, _)| hangable(world, e.id()))
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.first().copied()
}

/// A stand beside `patient` (or under them) with something hanging on
/// it, the first in reading order, and its bag's `PersistId`.
pub fn stand_beside(world: &World, grids: &Grids, patient: Entity) -> Option<(Position, u64)> {
    let at = *world.get::<Position>(patient)?;
    for dy in -1..=1i32 {
        for dx in -1..=1i32 {
            let (Ok(x), Ok(y)) = (
                u16::try_from(i32::from(at.x) + dx),
                u16::try_from(i32::from(at.y) + dy),
            ) else {
                continue;
            };
            let stand = Position { x, y, ..at };
            if !is_stand(grids, stand) {
                continue;
            }
            if let Some((bag, _)) = hung_on(world, stand) {
                return Some((stand, bag));
            }
        }
    }
    None
}

/// The person with a body and `PersistId` `id`.
fn body_by_id(world: &World, id: u64) -> Option<Entity> {
    read::with::<Body>(world)
        .find(|(e, _)| e.get::<PersistId>().is_some_and(|p| p.0 == id))
        .map(|(e, _)| e.id())
}

/// `who` hooks the patient `patient_id` (within reach, lying, beside a
/// stand with something on it) up to the IV, or unhooks them.
pub fn hook(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    patient_id: u64,
    on: bool,
) -> Result<(), IvRefusal> {
    let patient = body_by_id(world, patient_id).ok_or(IvRefusal::OutOfReach)?;
    let at = *world
        .get::<Position>(patient)
        .ok_or(IvRefusal::OutOfReach)?;
    if !in_reach(world, who, &at) {
        return Err(IvRefusal::OutOfReach);
    }
    if !on {
        world.entity_mut(patient).remove::<IvLine>();
        return Ok(());
    }
    if is_dead(world, patient) {
        return Err(IvRefusal::Dead);
    }
    if !is_lying(world, patient) {
        return Err(IvRefusal::NotLying);
    }
    let (stand, bag) = stand_beside(world, grids, patient).ok_or(IvRefusal::NothingHung)?;
    let line = IvLine { stand, bag };
    connect(world, who, patient, line);
    Ok(())
}

/// `who` runs `line` to `patient`, whatever else hangs on its stand.
pub(crate) fn connect(world: &mut World, who: Entity, patient: Entity, line: IvLine) {
    if world.get::<IvLine>(patient) != Some(&line) {
        world.entity_mut(patient).insert(line);
        practise(world, who, Work::Treat, Amount::Done);
    }
}

/// Whether `who`'s body is dead.
fn is_dead(world: &World, who: Entity) -> bool {
    world.get::<Body>(who).is_some_and(|b| b.dead)
}

/// Whether `patient`'s line still holds: they are alive and lie beside the
/// stand, and the bag still hangs on it.
fn line_holds(world: &World, grids: &Grids, patient: Entity, line: IvLine) -> Option<Entity> {
    let at = world.get::<Position>(patient)?;
    let beside = at.grid == line.stand.grid
        && at.z == line.stand.z
        && at.x.abs_diff(line.stand.x) <= 1
        && at.y.abs_diff(line.stand.y) <= 1;
    if !beside
        || is_dead(world, patient)
        || !is_lying(world, patient)
        || !is_stand(grids, line.stand)
    {
        return None;
    }
    let (bag, _) = read::with::<PersistId>(world).find(|(_, p)| p.0 == line.bag)?;
    (bag.get::<Position>() == Some(&line.stand)).then_some(bag.id())
}

/// One tick of every IV line, by the patients' `PersistId`: a bag
/// transfuses `iv.blood_per_tick`, a bottle moves `iv.reagents_per_tick`
/// of its reagents into the blood. A line that no longer holds, or whose
/// bag ran dry, comes out.
pub fn drip_all(world: &mut World, grids: &Grids, mut lines: Vec<(u64, Entity, IvLine)>) {
    lines.sort_unstable_by_key(|(id, _, _)| *id);
    for (_, patient, line) in lines {
        let flowing =
            line_holds(world, grids, patient, line).filter(|&bag| drip(world, patient, bag));
        if flowing.is_none() {
            world.entity_mut(patient).remove::<IvLine>();
        }
    }
}

/// One drop from `bag` into `patient`; false when there was nothing left.
fn drip(world: &mut World, patient: Entity, bag: Entity) -> bool {
    let rates = world.resource::<Defs>().medical.iv;
    if let Some(left) = blood_left(world, bag) {
        let defs = world.resource::<Defs>();
        let def = world
            .get::<Item>(bag)
            .and_then(|i| defs.item(i.item_type_id));
        let Some(kind) = def.and_then(|d| d.blood_bag).map(|b| b.blood_type) else {
            return false;
        };
        let amount = left.min(rates.blood_per_tick);
        if amount == 0 {
            return false;
        }
        world.entity_mut(bag).insert(BloodLeft(left - amount));
        if let Some(mut body) = world.get_mut::<Body>(patient) {
            body.transfuse(kind, amount);
        }
        return true;
    }
    let Some(mut contents) = medicine::contents(world, bag) else {
        return false;
    };
    if contents.is_empty() {
        return false;
    }
    let dose = contents.take(rates.reagents_per_tick);
    world.entity_mut(bag).insert(MedicineContents(contents));
    if let Some(mut body) = world.get_mut::<Body>(patient) {
        body.reagents.add_all(&dose);
    }
    true
}
