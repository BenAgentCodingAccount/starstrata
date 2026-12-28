//! Operations the player ordered ([`crate::game::medical::orders`]): when
//! one is due, and, for its owner's sheet, what it waits for.
//!
//! An order waits while anyone is bleeding or dying, the alarm is on, or
//! its patient sleeps, fights or has other orders, and for a surgeon who
//! knows enough. What else it takes (the part, the tools, a table) is
//! looked for as for any other care.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::assign::can_be_sent;
use super::places::{better, will_do_here};
use super::supplies::supply;
use super::{our_crew, wants, Remedy};
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::orders::{chosen, orders_of, MedicalOrder};
use crate::game::medical::surgery::OperationKind;
use crate::game::medical::{is_downed, Body, Organ};
use crate::game::persist_index::by_id;
use crate::game::skills::{level, may_take, Skill, Work};
use crate::game::sleep::is_asleep;

/// Why an order is not being carried out yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// Nothing holds it up.
    No,
    /// One before it comes first.
    Turn,
    Alarm,
    /// Someone needs help more.
    Others,
    /// The patient sleeps, fights, is busy with orders or possessed.
    Patient,
    /// The patient is on their feet and none of the player's people.
    Free,
    /// Nobody knows enough of medicine: it takes this level.
    Surgeon(u8),
    /// Those who do are busy or can't come.
    Busy,
    /// The chosen part is gone.
    PartGone,
    /// There is no table or bed to do it on.
    Table,
    /// The part or the tools can't be fetched.
    Supplies,
}

/// Whether `who` knows enough to do what was ordered.
pub(super) fn is_surgeon(world: &World, who: Entity) -> bool {
    let least = world.resource::<Defs>().surgery.order_level;
    may_take(world, who, Work::Surgery) && level(world, who, Skill::Medicine) >= least
}

/// What holds up operations on `patient`, short of what they take.
fn held_up(world: &World, patient: Entity) -> Waiting {
    if crate::game::defence::alarm(world) {
        return Waiting::Alarm;
    }
    let body = world.get::<Body>(patient);
    let dead = body.is_none_or(|b| b.dead);
    if !dead && !is_downed(world, patient) {
        if !allegiance_of(world, patient).is_player() {
            return Waiting::Free;
        }
        if is_asleep(world, patient) || !can_be_sent(world, patient) {
            return Waiting::Patient;
        }
    }
    let crew = our_crew(world);
    let def = &world.resource::<Defs>().medical;
    let pressing = crew.iter().filter_map(|&who| world.get::<Body>(who));
    let mut pressing = pressing.filter(|b| !b.dead);
    if pressing.any(|b| {
        b.stage(def) == crate::game::medical::Stage::Critical
            || b.bleeding.iter().any(|&b| b >= def.bleed.clot_below)
    }) {
        return Waiting::Others;
    }
    let mut able = crew
        .iter()
        .filter(|&&w| w != patient && is_surgeon(world, w));
    match able.next() {
        None => Waiting::Surgeon(world.resource::<Defs>().surgery.order_level),
        Some(_) => Waiting::No,
    }
}

/// The operation ordered on `patient` that is due now, if any.
pub(super) fn due(world: &World, patient: Entity) -> Option<(OperationKind, Organ)> {
    let body = world.get::<Body>(patient)?;
    let first = orders_of(world, patient).iter().find_map(|o| {
        let operation = o.operation(body)?;
        let is_there = match *o {
            MedicalOrder::Install { item, .. } => by_id(world, item).is_some(),
            _ => true,
        };
        is_there.then_some(operation)
    })?;
    (held_up(world, patient) == Waiting::No).then_some(first)
}

/// What each order on `patient` waits for.
pub fn waiting(world: &World, grids: &Grids, patient: Entity) -> Vec<Waiting> {
    let Some(body) = world.get::<Body>(patient) else {
        return Vec::new();
    };
    let held = held_up(world, patient);
    let mut turn = false;
    let mut out = Vec::new();
    for order in orders_of(world, patient) {
        let Some((kind, organ)) = order.operation(body) else {
            out.push(match crate::game::defence::alarm(world) {
                true => Waiting::Alarm,
                false => Waiting::No,
            });
            continue;
        };
        let gone = chosen(world, patient, organ).is_some_and(|id| by_id(world, id).is_none());
        let why = match held {
            _ if kind.puts_in() && gone => Waiting::PartGone,
            _ if turn => Waiting::Turn,
            Waiting::No => lacks(world, grids, patient, Remedy::Ordered(kind, organ)),
            why => why,
        };
        turn |= why != Waiting::PartGone;
        out.push(why);
    }
    out
}

/// What `remedy` still lacks for `patient`.
fn lacks(world: &World, grids: &Grids, patient: Entity, remedy: Remedy) -> Waiting {
    if !will_do_here(world, grids, patient, remedy)
        && better(world, grids, patient, remedy).is_none()
    {
        return Waiting::Table;
    }
    let crew = our_crew(world).into_iter();
    let able = crew.filter(|&w| w != patient && is_surgeon(world, w));
    let mut able = able.filter(|&w| can_be_sent(world, w)).peekable();
    if able.peek().is_none() {
        return Waiting::Busy;
    }
    match able.any(|w| supply(world, grids, w, patient, remedy).is_some()) {
        true => Waiting::No,
        false => Waiting::Supplies,
    }
}

/// Whether `patient` was ordered tended and has nothing left to treat.
pub(super) fn is_tended(world: &World, patient: Entity) -> bool {
    let ordered = orders_of(world, patient).contains(&MedicalOrder::Tend);
    let left = |w: &Remedy| !matches!(w, Remedy::Feed | Remedy::Ordered(..));
    ordered && !wants(world, patient).iter().any(left)
}
