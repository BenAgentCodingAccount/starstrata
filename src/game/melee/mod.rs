//! Hitting someone with what is in one's hand (`melee` in `items.ron`): a
//! wrench, a scalpel, an empty rifle. Whoever is right beside is hit, on some
//! part of them, past their armour as by any other attack. Anyone does it by
//! the same command; crew and raiders with nothing left to shoot use it on an
//! enemy who comes that near ([`fight_back`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::combat as log;
use crate::game::allegiance::are_hostile;
use crate::game::attack::Attack;
use crate::game::breach::cut::is_cutter;
use crate::game::breach::way_to;
use crate::game::defs::{Defs, MeleeDef};
use crate::game::equipment::{carried, Equipment};
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::{ammo, Stance, Weapon};
use crate::game::medical::armor::hit_body;
use crate::game::medical::{cuts, is_downed, Body, BodyPart};
use crate::game::orders::{give_next_tick, take_commands};
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::skills::{practise, Amount, Work};
use crate::game::world::{Heading, Item, PersistId, PlayerCommand, Position};

/// Someone struck a blow: ticks until they can strike the next. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swing(pub u16);

/// The item kind in `who`'s active hand and how it hits, if it does.
pub fn weapon_of(world: &World, who: Entity) -> Option<(u16, MeleeDef)> {
    let held = carried::active_stack(world, who)?;
    let kind = world.get::<Item>(held)?.item_type_id;
    Some((kind, world.resource::<Defs>().item(kind)?.melee?))
}

/// Whether someone at `a` reaches someone at `b`: on the next tile, corners
/// too, or right across a dock.
pub fn reaches(grids: &Grids, a: Position, b: Position) -> bool {
    let near = |a: u16, b: u16| a.abs_diff(b) <= 1;
    ((a.grid, a.z) == (b.grid, b.z) && near(a.x, b.x) && near(a.y, b.y))
        || way_to(grids, a, b).is_some()
}

/// Melee system: everyone's wait for the next blow, then each actor's
/// `Strike`.
pub fn melee_system(world: &mut World) {
    let swung: Vec<(Entity, u16)> = read::with::<Swing>(world)
        .map(|(e, swing)| (e.id(), swing.0))
        .collect();
    for (who, wait) in swung {
        match wait {
            0..=1 => world.entity_mut(who).remove::<Swing>(),
            _ => world.entity_mut(who).insert(Swing(wait - 1)),
        };
    }
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Strike { .. }));
    if orders.is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        for order in orders {
            if let PlayerCommand::Strike { who } = order.command {
                let _ = strike(world, grids, order.actor, who);
            }
        }
    });
}

/// `who` strikes `foe` with what is in their hand. `None` when they can't:
/// it is nothing to hit with, they just struck, or `foe` is not beside them.
fn strike(world: &mut World, grids: &Grids, who: Entity, foe: u64) -> Option<()> {
    let (kind, blow) = weapon_of(world, who)?;
    let foe = by_id(world, foe).filter(|&foe| foe != who && world.get::<Body>(foe).is_some())?;
    let (&at, &to) = (world.get::<Position>(who)?, world.get::<Position>(foe)?);
    if world.get::<Swing>(who).is_some() || !reaches(grids, at, to) {
        return None;
    }
    let way = way_to(grids, at, to).and_then(|(dx, dy)| Heading::from_offset(dx, dy));
    if let (Some(way), Some(mut heading)) = (way, world.get_mut::<Heading>(who)) {
        *heading = way;
    }
    let part = {
        let mut rng = world.resource_mut::<SimRng>();
        BodyPart::ALL[rng.range(0, BodyPart::COUNT as u32 - 1) as usize]
    };
    land(world, who, foe, part, (kind, blow));
    Some(())
}

/// A `blow` with an item of `kind` by `who` lands on `foe`'s `part`.
pub(crate) fn land(
    world: &mut World,
    who: Entity,
    foe: Entity,
    part: BodyPart,
    (kind, blow): (u16, MeleeDef),
) {
    world.entity_mut(who).insert(Swing(blow.ticks));
    let landed = hit_body(world, foe, part, &Attack::new(blow.damage, blow.kind));
    let id = |e: Entity| world.get::<PersistId>(e).map(|p| p.0);
    let told = log::Shot {
        weapon: Weapon::Gun(kind),
        shooter: id(who).unwrap_or(0),
        meant: id(foe),
        from: world.get::<Position>(who).copied().unwrap_or_default(),
    };
    log::hit(world, &told, foe, part, &landed);
    if are_hostile(world, who, foe) {
        practise(world, who, Work::Shooting, Amount::Done);
    }
    if blow.cuts_user_pct > 0 && world.resource_mut::<SimRng>().range(1, 100) <= blow.cuts_user_pct
    {
        if let Some(hand) = world.get::<Equipment>(who).map(|e| e.active) {
            cuts::handled(world, who, kind, hand);
        }
    }
}

/// `who`, with nothing to shoot, strikes the first of `foes` still up who is
/// beside them, if what they hold is any good for it.
pub(crate) fn fight_back(world: &mut World, grids: &Grids, who: Entity, foes: &[Entity]) {
    if world.get::<Swing>(who).is_some() || weapon_of(world, who).is_none() {
        return;
    }
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    let beside = |foe: &Entity| {
        let at = world.get::<Position>(*foe);
        at.is_some_and(|&at| reaches(grids, here, at)) && !is_downed(world, *foe)
    };
    let Some(foe) = foes.iter().copied().find(beside) else {
        return;
    };
    let cutter = carried::active_stack(world, who).filter(|&i| is_cutter(world, i));
    let command = match cutter.filter(|&i| ammo::can_shoot(world, i)) {
        Some(_) => {
            let ready = world.get::<Stance>(who).is_some_and(|s| s.wait == 0);
            let to = world.get::<Position>(foe).filter(|to| to.grid == here.grid);
            let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
            to.filter(|_| ready).map(|to| PlayerCommand::Fire {
                x: middle(to.x),
                y: middle(to.y),
            })
        }
        None => {
            let id = world.get::<PersistId>(foe);
            id.map(|id| PlayerCommand::Strike { who: id.0 })
        }
    };
    if let Some(command) = command {
        give_next_tick(world, who, [command]);
    }
}

#[cfg(test)]
mod tests;
