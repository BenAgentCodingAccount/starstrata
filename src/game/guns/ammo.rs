//! What is loaded in guns, magazines and power cells.
//!
//! A magazine or cell keeps its count in [`Rounds`], a gun what feeds it in
//! [`GunLoad`]; either without one is as it was made: full. A magazine in
//! a gun is not an item: going in, its item is used up and the gun takes
//! over its count; coming out, a new one is made with what is left. The
//! rounds inside weigh what they weigh loose ([`loaded_mass_g`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::crafting::{gear, VariantId};
use crate::game::defs::{scaled, ClipDef, Defs, GunDef, GunFeed, Stat};
use crate::game::equipment::rules::pick_up;
use crate::game::equipment::{carried, stock, Equipment};
use crate::game::world::{Item, Position};

/// The rounds in a magazine, or the shots left in a power cell.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rounds(pub u32);

/// What is in a gun.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GunLoad {
    /// The rounds (or shots) in its magazine or cell, or loaded loose;
    /// `None` with no magazine or cell in it. Always `Some` for a gun
    /// loaded loose.
    pub fed: Option<u32>,
    /// A round in the chamber, besides. Only guns fed by a magazine of
    /// rounds have a chamber.
    pub chambered: bool,
    /// What the magazine or cell in it is like, as [`Item::variant`].
    /// SAVE_VERSION 125+.
    pub clip: Option<VariantId>,
}

/// Why something can't be loaded or unloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadRefusal {
    /// It does not go in there.
    WrongKind,
    /// There is no room.
    Full,
    /// There is nothing to load or take out.
    Empty,
    /// It isn't carried.
    NotCarried,
}

fn kind(world: &World, item: Entity) -> Option<u16> {
    Some(world.get::<Item>(item)?.item_type_id)
}

/// `item`'s gun definition, if it is a gun.
pub fn gun_def(world: &World, item: Entity) -> Option<&GunDef> {
    let kind = kind(world, item)?;
    world.resource::<Defs>().item(kind)?.gun.as_ref()
}

/// `item`'s magazine or cell definition, if it is one.
pub fn clip_def(world: &World, item: Entity) -> Option<&ClipDef> {
    let kind = kind(world, item)?;
    world.resource::<Defs>().item(kind)?.clip.as_ref()
}

/// Whether `gun` has a chamber: its magazine holds rounds.
fn has_chamber(defs: &Defs, gun: &GunDef) -> bool {
    defs.clip_of(gun).is_some_and(|c| c.round.is_some())
}

/// The most a plain `gun` is fed by, the chamber's not counted.
pub fn feed_holds(defs: &Defs, gun: &GunDef) -> u32 {
    match gun.feed {
        GunFeed::Loose { holds, .. } | GunFeed::Own { holds, .. } => holds,
        GunFeed::Clip { .. } => defs.clip_of(gun).map_or(0, |c| c.holds),
    }
}

/// The most rounds (or shots) that feed the gun `item` as it is, the
/// chamber's not counted: a magazine's or cell's go by the one in it.
pub fn gun_holds(world: &World, item: Entity) -> Option<u32> {
    let gun = gun_def(world, item)?;
    let plain = feed_holds(world.resource::<Defs>(), gun);
    let by = match gun.feed {
        GunFeed::Clip { .. } => {
            let clip = world.get::<GunLoad>(item).and_then(|l| l.clip);
            gear::variant_mult(world, clip, Stat::AmmoCap)
        }
        _ => gear::mult(world, item, Stat::AmmoCap),
    };
    Some(scaled(plain, by))
}

/// The most the magazine or cell `item` holds, if it is one.
pub fn clip_holds(world: &World, item: Entity) -> Option<u32> {
    let holds = clip_def(world, item)?.holds;
    Some(scaled(holds, gear::mult(world, item, Stat::AmmoCap)))
}

/// What is in the gun `item` now, if it is a gun.
pub fn gun_load(world: &World, item: Entity) -> Option<GunLoad> {
    let gun = gun_def(world, item)?;
    if let Some(load) = world.get::<GunLoad>(item) {
        return Some(*load);
    }
    Some(GunLoad {
        fed: gun_holds(world, item),
        chambered: has_chamber(world.resource::<Defs>(), gun),
        clip: None,
    })
}

/// The rounds (or shots) in the magazine or cell `item`, if it is one.
pub fn rounds(world: &World, item: Entity) -> Option<u32> {
    let holds = clip_holds(world, item)?;
    Some(world.get::<Rounds>(item).map_or(holds, |r| r.0))
}

/// Move a round from what feeds `item` into its empty chamber.
pub(super) fn chamber(world: &mut World, item: Entity) {
    let Some(mut load) = gun_load(world, item) else {
        return;
    };
    let defs = world.resource::<Defs>();
    let chambers = gun_def(world, item).is_some_and(|g| has_chamber(defs, g));
    if let (true, false, Some(fed @ 1..)) = (chambers, load.chambered, load.fed) {
        load.fed = Some(fed - 1);
        load.chambered = true;
        world.entity_mut(item).insert(load);
    }
}

/// Put one shot back into the power cell `item`, or the one in the gun
/// `item`. False for anything else, and when it is full or the gun has no
/// cell in it.
pub(super) fn recharge(world: &mut World, item: Entity) -> bool {
    if let (Some(clip), Some(holds)) = (clip_def(world, item), clip_holds(world, item)) {
        let cell = clip.round.is_none();
        let left = rounds(world, item).unwrap_or(holds);
        if !cell || left >= holds {
            return false;
        }
        world.entity_mut(item).insert(Rounds(left + 1));
        return true;
    }
    let defs = world.resource::<Defs>();
    let clip = gun_def(world, item).and_then(|g| defs.clip_of(g));
    clip.is_some_and(|c| c.round.is_none()) && add_shot(world, item)
}

/// Put one shot back into the gun `item`. False when it is full or has
/// nothing in it to charge.
pub(super) fn add_shot(world: &mut World, item: Entity) -> bool {
    let (Some(mut load), Some(holds)) = (gun_load(world, item), gun_holds(world, item)) else {
        return false;
    };
    let Some(left) = load.fed.filter(|&left| left < holds) else {
        return false;
    };
    load.fed = Some(left + 1);
    world.entity_mut(item).insert(load);
    true
}

/// Whether the gun `item` has a round (or shot) to shoot.
pub fn can_shoot(world: &World, item: Entity) -> bool {
    let (Some(load), Some(gun)) = (gun_load(world, item), gun_def(world, item)) else {
        return false;
    };
    let chambers = has_chamber(world.resource::<Defs>(), gun);
    load.chambered || (!chambers && load.fed.is_some_and(|fed| fed > 0))
}

/// Use up one round (or shot) of the gun `item`: the chambered one, with
/// the next chambered after it, or one of what feeds it. False when there
/// is none.
pub(in crate::game) fn spend(world: &mut World, item: Entity) -> bool {
    let Some(mut load) = gun_load(world, item) else {
        return false;
    };
    let defs = world.resource::<Defs>();
    let chambers = gun_def(world, item).is_some_and(|g| has_chamber(defs, g));
    match load.fed {
        _ if load.chambered => load.chambered = false,
        Some(fed @ 1..) if !chambers => load.fed = Some(fed - 1),
        _ => return false,
    }
    world.entity_mut(item).insert(load);
    chamber(world, item);
    true
}

/// `who` loads `ammo` into `into`, both carried: a magazine or cell into a
/// gun (what was in it comes out), or as many rounds of a stack as fit into
/// a magazine or a gun loaded loose. A gun with an empty chamber then
/// chambers a round.
pub fn load(world: &mut World, who: Entity, ammo: Entity, into: Entity) -> Result<(), LoadRefusal> {
    for item in [ammo, into] {
        carried::find(world, who, item).ok_or(LoadRefusal::NotCarried)?;
    }
    let ammo_kind = kind(world, ammo).ok_or(LoadRefusal::WrongKind)?;
    let feed = gun_def(world, into).map(|g| g.feed);
    if let Some(GunFeed::Clip { item }) = feed {
        if item != ammo_kind {
            return Err(LoadRefusal::WrongKind);
        }
        let left = rounds(world, ammo).ok_or(LoadRefusal::WrongKind)?;
        let mut load = gun_load(world, into).ok_or(LoadRefusal::WrongKind)?;
        let clip = world.get::<Item>(ammo).and_then(|i| i.variant);
        stock::use_one(world, who, ammo).map_err(|_| LoadRefusal::NotCarried)?;
        let out = load.fed.replace(left);
        let was = std::mem::replace(&mut load.clip, clip);
        world.entity_mut(into).insert(load);
        chamber(world, into);
        if let Some(out) = out {
            give_clip(world, who, (ammo_kind, was), out);
        }
        return Ok(());
    }
    let (round, holds) = match feed {
        Some(GunFeed::Loose { item, .. }) => (Some(item), gun_holds(world, into)),
        _ => {
            let round = clip_def(world, into).and_then(|c| c.round);
            (round, clip_holds(world, into))
        }
    };
    if round != Some(ammo_kind) {
        return Err(LoadRefusal::WrongKind);
    }
    let held = match gun_load(world, into) {
        Some(load) => load.fed.unwrap_or(0),
        None => rounds(world, into).unwrap_or(0),
    };
    let stack = world.get::<Item>(ammo).map_or(0, |i| i.stack_count);
    let take = u32::from(stack).min(holds.unwrap_or(0).saturating_sub(held));
    if take == 0 {
        return Err(LoadRefusal::Full);
    }
    for _ in 0..take {
        stock::use_one(world, who, ammo).map_err(|_| LoadRefusal::NotCarried)?;
    }
    set_held(world, into, held + take);
    Ok(())
}

/// Set the rounds in a magazine, or loaded loose in a gun.
fn set_held(world: &mut World, item: Entity, count: u32) {
    match gun_load(world, item) {
        Some(load) => world.entity_mut(item).insert(GunLoad {
            fed: Some(count),
            ..load
        }),
        None => world.entity_mut(item).insert(Rounds(count)),
    };
}

/// `who` takes out of the carried `item`: a gun's magazine or cell, and
/// with none in it the chambered round; a loose gun's or a magazine's
/// rounds. It goes to their hands or worn storage, else to their feet. A
/// power cell's charge does not come out.
pub fn unload(world: &mut World, who: Entity, item: Entity) -> Result<(), LoadRefusal> {
    carried::find(world, who, item).ok_or(LoadRefusal::NotCarried)?;
    if let Some(load) = gun_load(world, item) {
        let feed = gun_def(world, item).ok_or(LoadRefusal::WrongKind)?.feed;
        return match (feed, load.fed) {
            (GunFeed::Clip { item: clip }, Some(left)) => {
                let was = load.clip;
                let load = GunLoad {
                    fed: None,
                    clip: None,
                    ..load
                };
                world.entity_mut(item).insert(load);
                give_clip(world, who, (clip, was), left);
                Ok(())
            }
            (GunFeed::Clip { item: clip }, None) if load.chambered => {
                let round = (world.resource::<Defs>().item(clip))
                    .and_then(|d| d.clip.as_ref()?.round)
                    .ok_or(LoadRefusal::WrongKind)?;
                world.entity_mut(item).insert(GunLoad {
                    chambered: false,
                    ..load
                });
                give_rounds(world, who, round, 1);
                Ok(())
            }
            (GunFeed::Loose { item: round, .. }, Some(left @ 1..)) => {
                set_held(world, item, 0);
                give_rounds(world, who, round, left);
                Ok(())
            }
            _ => Err(LoadRefusal::Empty),
        };
    }
    let round = (clip_def(world, item).and_then(|c| c.round)).ok_or(LoadRefusal::WrongKind)?;
    let left = rounds(world, item).unwrap_or(0);
    if left == 0 {
        return Err(LoadRefusal::Empty);
    }
    set_held(world, item, 0);
    give_rounds(world, who, round, left);
    Ok(())
}

/// `who` reloads what is in their active hand, a gun or a magazine, with
/// the best they carry: the fullest magazine or cell with more in it than
/// the gun's own (the first in carried order when equal), or loose rounds
/// stack by stack until full.
pub fn reload(world: &mut World, who: Entity) -> Result<(), LoadRefusal> {
    let held = world
        .get::<Equipment>(who)
        .and_then(|e| e.get(e.active.slot()))
        .ok_or(LoadRefusal::NotCarried)?;
    let feed = gun_def(world, held).map(|g| g.feed);
    if let Some(GunFeed::Clip { item }) = feed {
        let in_gun = gun_load(world, held).and_then(|l| l.fed).unwrap_or(0);
        let mut best: Option<(u32, Entity)> = None;
        for c in carried(world, who) {
            let left = rounds(world, c.item).filter(|_| kind(world, c.item) == Some(item));
            let Some(left) = left.filter(|&n| n > best.map_or(in_gun, |(n, _)| n)) else {
                continue;
            };
            best = Some((left, c.item));
        }
        let (_, clip) = best.ok_or(LoadRefusal::Empty)?;
        return load(world, who, clip, held);
    }
    let round = match feed {
        Some(GunFeed::Loose { item, .. }) => Some(item),
        _ => clip_def(world, held).and_then(|c| c.round),
    };
    let round = round.ok_or(LoadRefusal::WrongKind)?;
    let mut done = Err(LoadRefusal::Empty);
    for c in carried(world, who) {
        if kind(world, c.item) == Some(round) {
            match load(world, who, c.item, held) {
                Err(LoadRefusal::Full) if done.is_ok() => break,
                result => done = result,
            }
        }
    }
    done
}

/// Whether `who` can shoot the gun `gun` now or after a reload: it has a
/// round (or shot) in it ([`can_shoot`]), or they carry a magazine or
/// cell of its kind with something in it, or loose rounds it takes.
pub fn has_ammo_for(world: &World, who: Entity, gun: Entity) -> bool {
    if can_shoot(world, gun) {
        return true;
    }
    let Some(def) = gun_def(world, gun) else {
        return false;
    };
    let feeds = |item: Entity| match def.feed {
        GunFeed::Clip { item: clip } => {
            kind(world, item) == Some(clip) && rounds(world, item).is_some_and(|n| n > 0)
        }
        GunFeed::Loose { item: round, .. } => kind(world, item) == Some(round),
        GunFeed::Own { .. } => false,
    };
    carried(world, who).into_iter().any(|c| feeds(c.item))
}

/// Give `who` a magazine or cell, `(kind, variant)`, with `left` in it.
fn give_clip(world: &mut World, who: Entity, (clip, variant): (u16, Option<VariantId>), left: u32) {
    let Some(at) = world.get::<Position>(who).copied() else {
        return;
    };
    for item in stock::put_down(world, at, clip, 1) {
        world.entity_mut(item).insert(Rounds(left));
        if let Some(mut item) = world.get_mut::<Item>(item) {
            item.variant = variant;
        }
        let _ = pick_up(world, who, item, u16::MAX);
    }
}

/// Give `who` `count` loose rounds.
fn give_rounds(world: &mut World, who: Entity, round: u16, count: u32) {
    if let Some(at) = world.get::<Position>(who).copied() {
        let count = u16::try_from(count).unwrap_or(u16::MAX);
        stock::give(world, who, at, round, count);
    }
}

/// The mass, in grams, of what is loaded in `item`: the rounds in a
/// magazine; a gun's magazine or cell, its rounds and the chambered one.
pub fn loaded_mass_g(world: &World, item: Entity) -> u64 {
    let defs = world.resource::<Defs>();
    let mass = |kind: u16| u64::from(defs.item(kind).map_or(0, |d| d.mass_g));
    if let (Some(gun), Some(load)) = (gun_def(world, item), gun_load(world, item)) {
        let fed = u64::from(load.fed.unwrap_or(0));
        return match gun.feed {
            GunFeed::Own { .. } => 0,
            GunFeed::Loose { item, .. } => fed * mass(item),
            GunFeed::Clip { item } => {
                let round = defs.clip_of(gun).and_then(|c| c.round).map_or(0, mass);
                let clip = load.fed.map_or(0, |_| mass(item));
                clip + (fed + u64::from(load.chambered)) * round
            }
        };
    }
    let round = clip_def(world, item).and_then(|c| c.round).map_or(0, mass);
    u64::from(rounds(world, item).unwrap_or(0)) * round
}
