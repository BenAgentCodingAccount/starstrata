//! Parts fitted into machines: which component is in which socket, and what
//! that makes of the machine.
//!
//! A kind of machine has a socket for each kind of part in `crafting.ron`
//! (`machines`). What is in them is kept as [`InstalledParts`]: on an
//! object's entity (the reactor), on a building site's until it is built,
//! and for a machine that is a tile by its place on its level
//! ([`Level::installed_parts`]). A machine works without any, just as its
//! definition says, and a plain part changes nothing.
//!
//! What good parts do is worked out **only when they change**, by
//! [`recompute_machine_stats`], and kept in the machine's [`StatOverrides`].
//! Nothing else reads the parts as the game runs.
//!
//! A part is an item: taken out, or left when the machine is gone, it is the
//! very one that went in. A wreck keeps its parts, and works as it did once
//! it is mended.

use std::collections::BTreeMap;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{ItemVariants, VariantId};
use crate::game::activity::other;
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::defs::{combined, Defs, EffectDef, Host, MachineDef, Stat, StatOverrides, PLAIN};
use crate::game::equipment::{carried, stock};
use crate::game::grid::{Grids, TileOverride};
use crate::game::level::Level;
use crate::game::objects::build::site_over;
use crate::game::objects::object_at;
use crate::game::orders::take_commands;
use crate::game::schedule::with_grids;
use crate::game::systems::{nearest_walkable, notify};
use crate::game::workplace::level_of;
use crate::game::world::{Heading, Item, PersistId, PlayerCommand, Position, TileKind, TileMap};

#[cfg(test)]
mod tests;

/// One part in something: the item it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InstalledPart {
    /// The item kind, which is also the socket it is in.
    pub item: u16,
    pub variant: Option<VariantId>,
}

/// What is fitted into something, one of a kind, by kind. Never empty where
/// it is kept. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InstalledParts(pub Vec<InstalledPart>);

impl InstalledParts {
    /// The part of kind `item`, if there is one.
    pub fn get(&self, item: u16) -> Option<InstalledPart> {
        self.0.iter().find(|p| p.item == item).copied()
    }

    /// Put `part` in, and take out the one that was in its place.
    pub fn put(&mut self, part: InstalledPart) -> Option<InstalledPart> {
        match self.0.binary_search_by_key(&part.item, |p| p.item) {
            Ok(i) => Some(std::mem::replace(&mut self.0[i], part)),
            Err(i) => {
                self.0.insert(i, part);
                None
            }
        }
    }

    /// Whether these can be, for loading a save.
    pub(crate) fn is_valid(&self, defs: &Defs, variants: &ItemVariants) -> bool {
        !self.0.is_empty()
            && self.0.windows(2).all(|p| p[0].item < p[1].item)
            && (self.0.iter())
                .all(|p| defs.item(p.item).is_some() && variants.fits(p.item, p.variant))
    }
}

/// Which component of a kind is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PartWish {
    /// The best there is.
    Best,
    /// The best of those mostly made of this item kind.
    Of(u16),
}

impl PartWish {
    /// Whether an item of `variant` is one.
    pub fn suits(self, variants: &ItemVariants, variant: Option<VariantId>) -> bool {
        let made = || variants.get(variant?)?.material;
        match self {
            Self::Best => true,
            Self::Of(material) => made() == Some(material),
        }
    }

    /// The material asked for, if one is.
    pub fn material(self) -> Option<u16> {
        match self {
            Self::Best => None,
            Self::Of(material) => Some(material),
        }
    }
}

/// How much more a component of kind `part` and `variant` does than a plain
/// one, by all that `effects` go by; by how good it is at everything when
/// they go by none of it. More is better, 0 is a plain one.
pub fn worth(
    variants: &ItemVariants,
    effects: &[EffectDef],
    part: u16,
    variant: Option<VariantId>,
) -> i64 {
    let Some(made) = variant.and_then(|id| variants.get(id)) else {
        return 0;
    };
    // How good one has to be to change nothing.
    let plain = |e: &EffectDef| {
        let (low, high) = (i64::from(e.low), i64::from(e.high));
        match high - low {
            0 => 500,
            all => (i64::from(PLAIN) - low) * 1000 / all,
        }
    };
    let its = effects.iter().filter(|e| e.part == part);
    let gains = its.filter_map(|e| Some(i64::from(made.stat(e.from)?) - plain(e)));
    let gains: Vec<i64> = gains.collect();
    match gains.is_empty() {
        true => made.stats.iter().map(|&(_, n)| i64::from(n) - 500).sum(),
        false => gains.iter().sum(),
    }
}

/// The parts in the machines of a level that are tiles, by `(x, y)`.
pub type TileParts = BTreeMap<(u16, u16), InstalledParts>;

/// Something parts go into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    /// The one that is the tile there.
    Tile(Position),
    /// An object's entity.
    Object(Entity),
    /// One going up: the entity of its site.
    Site(Entity),
}

/// What `machine` is, or will be.
fn host_of(world: &World, grids: &Grids, machine: Machine) -> Option<Host> {
    match machine {
        Machine::Tile(at) => {
            let kind = level_of(grids, at)?.tile_map.tile(at.x, at.y)?;
            Some(Host::Tile(kind))
        }
        Machine::Object(object) => {
            let made = world.get::<crate::game::world::Decoration>(object)?;
            Some(Host::Object(made.kind))
        }
        Machine::Site(site) => {
            let action = world.get::<ConstructionSite>(site)?.action;
            host_built(world.resource(), action)
        }
    }
}

/// What `action` builds, as something parts could go into.
fn host_built(defs: &Defs, action: SiteAction) -> Option<Host> {
    match action {
        SiteAction::Build(structure) => Some(Host::Tile(defs.structure(structure).becomes)),
        SiteAction::BuildObject(kind) => Some(Host::Object(kind)),
        _ => None,
    }
}

/// The machine `action` builds, if parts go into it.
pub fn machine_built(defs: &Defs, action: SiteAction) -> Option<&MachineDef> {
    defs.crafting.machine(host_built(defs, action)?)
}

/// The machine at `at` that has sockets, or is being built there, and what
/// goes into it. `None` for a wreck too.
pub fn machine_at<'a>(
    world: &'a World,
    grids: &Grids,
    at: Position,
) -> Option<(Machine, &'a MachineDef)> {
    let site = site_over(world, at).map(|(site, _)| Machine::Site(site));
    let object = object_at(world, at).map(|o| Machine::Object(o.entity));
    let all = site.into_iter().chain(object).chain([Machine::Tile(at)]);
    let crafting = &world.resource::<Defs>().crafting;
    all.into_iter()
        .find_map(|m| Some((m, crafting.machine(host_of(world, grids, m)?)?)))
}

/// What is fitted into `machine`.
pub fn parts_of<'a>(
    world: &'a World,
    grids: &'a Grids,
    machine: Machine,
) -> Option<&'a InstalledParts> {
    match machine {
        Machine::Tile(at) => level_of(grids, at)?.installed_parts.get(&at.xy()),
        Machine::Object(entity) | Machine::Site(entity) => world.get(entity),
    }
}

/// Whether the machine at `at` has a socket for `part` and not just the same
/// in it.
pub fn takes(world: &World, grids: &Grids, at: Position, part: InstalledPart) -> bool {
    machine_at(world, grids, at).is_some_and(|(machine, def)| {
        let now = parts_of(world, grids, machine).and_then(|p| p.get(part.item));
        def.parts.contains(&part.item) && now != Some(part)
    })
}

/// What `parts` do to a machine of `def`: its multipliers.
pub fn effects_of(
    def: &MachineDef,
    variants: &ItemVariants,
    parts: Option<&InstalledParts>,
) -> BTreeMap<Stat, i64> {
    combined(&def.effects, |effect| {
        let part = parts?.get(effect.part)?;
        variants.get(part.variant?)?.stat(effect.from)
    })
}

/// Work out what the parts in `machine` make of it and keep that as its
/// [`StatOverrides`]. **The only place that does**, called when it is built
/// and when a part goes in or out, never as the game runs. Overrides that
/// parts don't touch stay as they are.
pub fn recompute_machine_stats(world: &mut World, grids: &mut Grids, machine: Machine) {
    // One going up does nothing yet.
    if matches!(machine, Machine::Site(_)) {
        return;
    }
    let Some(host) = host_of(world, grids, machine) else {
        return;
    };
    let defs = world.resource::<Defs>();
    let Some(def) = defs.crafting.machine(host) else {
        return;
    };
    let parts = parts_of(world, grids, machine);
    let worked_out = effects_of(def, world.resource(), parts);
    let governed: Vec<Stat> = def.effects.iter().map(|e| e.stat).collect();
    let renew = |stats: &mut StatOverrides| {
        stats.0.retain(|stat, _| !governed.contains(stat));
        stats.0.extend(worked_out);
    };
    match machine {
        Machine::Tile(at) => {
            let battery = defs.battery();
            let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
                return;
            };
            let Host::Tile(kind) = host else { return };
            let before = level.tile_override(at.x, at.y).cloned();
            let mut stats = before.clone().unwrap_or_default();
            renew(&mut stats);
            if before.unwrap_or_default() != stats {
                match stats.is_empty() {
                    true => level.remove_tile_override(at.x, at.y),
                    false => level.set_tile_override(at.x, at.y, TileOverride { kind, stats }),
                };
            }
            // What a smaller bank can't hold is lost.
            let most = crate::game::power::battery::of_tile(level, battery, at.xy()).capacity;
            if let Some(charge) = level.batteries.get_mut(&at.xy()) {
                *charge = (*charge).min(most);
            }
        }
        Machine::Object(object) => {
            let before = world.get::<StatOverrides>(object).cloned();
            let mut stats = before.unwrap_or_default();
            renew(&mut stats);
            match stats.is_empty() {
                true => world.entity_mut(object).remove::<StatOverrides>(),
                false => world.entity_mut(object).insert(stats),
            };
        }
        Machine::Site(_) => {}
    }
}

/// Fit `parts` into `machine`, each in place of what was in its socket,
/// which is given back.
fn install(
    world: &mut World,
    grids: &mut Grids,
    machine: Machine,
    parts: InstalledParts,
) -> Vec<InstalledPart> {
    if parts.0.is_empty() {
        return Vec::new();
    }
    let mut now = parts_of(world, grids, machine).cloned().unwrap_or_default();
    let out = parts.0.into_iter().filter_map(|p| now.put(p)).collect();
    match machine {
        Machine::Tile(at) => {
            if let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) {
                level.installed_parts.insert(at.xy(), now);
            }
        }
        Machine::Object(entity) | Machine::Site(entity) => {
            world.entity_mut(entity).insert(now);
        }
    }
    recompute_machine_stats(world, grids, machine);
    out
}

/// What was built at `at` gets the parts put into its site.
pub(crate) fn built(world: &mut World, grids: &mut Grids, at: Position, parts: InstalledParts) {
    let machine = match object_at(world, at) {
        Some(object) => Machine::Object(object.entity),
        None => Machine::Tile(at),
    };
    let left = match host_of(world, grids, machine)
        .is_some_and(|host| world.resource::<Defs>().crafting.machine(host).is_some())
    {
        true => install(world, grids, machine, parts),
        false => parts.0,
    };
    put_near(world, grids, at, left);
}

/// Take the parts off the entity of a site or an object about to go.
pub(crate) fn lift(world: &mut World, entity: Entity) -> InstalledParts {
    let parts = world.entity_mut(entity).take::<InstalledParts>();
    parts.unwrap_or_default()
}

/// Take the parts out of the tile at `at` of `level` if the machine they
/// were in is gone. A wreck keeps them.
pub(crate) fn lift_loose(defs: &Defs, level: &mut Level, at: Position) -> Vec<InstalledPart> {
    let map = &level.tile_map;
    let was = map.wreck(at.x, at.y).map(|w| w.was);
    let kind: Option<TileKind> = was.or_else(|| map.tile(at.x, at.y));
    let kept = kind.and_then(|k| defs.crafting.machine(Host::Tile(k)));
    let Some(parts) = level.installed_parts.get(&at.xy()) else {
        return Vec::new();
    };
    if kept.is_some_and(|def| parts.0.iter().all(|p| def.parts.contains(&p.item))) {
        return Vec::new();
    }
    level.remove_tile_override(at.x, at.y);
    let parts = level.installed_parts.remove(&at.xy());
    parts.map_or(Vec::new(), |p| p.0)
}

/// The tile at `at` changed: if a machine is gone from it, its parts are
/// left there.
pub(crate) fn tile_changed(world: &mut World, grids: &mut Grids, at: Position) {
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    if level.installed_parts.contains_key(&at.xy()) {
        let loose = lift_loose(world.resource::<Defs>(), level, at);
        put_near(world, grids, at, loose);
    }
}

/// Leave `parts` at `at`, or where that blocks on the nearest tile that does
/// not.
fn put_near(world: &mut World, grids: &Grids, at: Position, parts: Vec<InstalledPart>) {
    if let Some(level) = level_of(grids, at) {
        put_near_on(world, &level.tile_map, at, parts);
    }
}

/// [`put_near`], on `map`: its level's.
pub(crate) fn put_near_on(
    world: &mut World,
    map: &TileMap,
    at: Position,
    parts: Vec<InstalledPart>,
) {
    if parts.is_empty() {
        return;
    }
    let ground = match map.is_blocked(at.x, at.y) {
        true => nearest_walkable(map, at.x, at.y).map(|(x, y)| at.with_xy(x, y)),
        false => Some(at),
    };
    if let Some(ground) = ground {
        put_down(world, ground, parts);
    }
}

/// Leave `parts` on the ground at `at`.
pub(crate) fn put_down(world: &mut World, at: Position, parts: Vec<InstalledPart>) {
    for part in parts {
        stock::pile_up_made(world, at, (part.item, part.variant), 1);
    }
}

/// Give `parts` to `who`, or leave at their feet what they have no room for.
pub(crate) fn give_back(world: &mut World, who: Entity, parts: Vec<InstalledPart>) {
    let Some(&here) = world.get::<Position>(who) else {
        return;
    };
    for part in parts {
        stock::give_made(world, who, here, (part.item, part.variant), 1);
    }
}

/// What the stack `item` is as a part.
pub fn as_part(world: &World, item: Entity) -> Option<InstalledPart> {
    let item = world.get::<Item>(item)?;
    Some(InstalledPart {
        item: item.item_type_id,
        variant: item.variant,
    })
}

/// `who` fits one of the stack `item` they carry into the machine, or the
/// building site of one, that they face, and gets back what was in its
/// place. Whether it went in.
pub fn fit(world: &mut World, grids: &mut Grids, who: Entity, item: Entity) -> bool {
    let faced = world.get::<Position>(who).zip(world.get::<Heading>(who));
    let faced = faced.and_then(|(at, &way)| at.faced(way).map(|(x, y)| at.with_xy(x, y)));
    let (Some(at), Some(part)) = (faced, as_part(world, item)) else {
        return false;
    };
    let stack = world.get::<Item>(item).copied();
    if !takes(world, grids, at, part) {
        return false;
    }
    let machine = machine_at(world, grids, at).map(|(machine, _)| machine);
    let (Some(machine), Some(stack)) = (machine, stack) else {
        return false;
    };
    if stock::use_one(world, who, item).is_err() {
        return false;
    }
    let out = install(world, grids, machine, InstalledParts(vec![part]));
    other::fitted(world, who, stack);
    notify(world, who, "Fitted");
    give_back(world, who, out);
    true
}

/// Carries out [`PlayerCommand::Fit`], with the other uses of what is ahead.
pub fn fit_system(world: &mut World) {
    for order in take_commands(world, |c| matches!(c, PlayerCommand::Fit { .. })) {
        let PlayerCommand::Fit { item } = order.command else {
            continue;
        };
        let who = order.actor;
        if let Some(stack) = carried::find_by_id(world, who, item) {
            with_grids(world, |world, grids| fit(world, grids, who, stack.item));
        }
    }
}

/// The stack of `part` that `who` got when they fetched `item`: itself, else
/// one like it that it went onto.
pub(crate) fn fetched(world: &World, who: Entity, item: u64, part: InstalledPart) -> Option<u64> {
    if carried::find_by_id(world, who, item).is_some() {
        return Some(item);
    }
    let all = carried::carried(world, who);
    let same = all.iter().find(|c| as_part(world, c.item) == Some(part))?;
    Some(world.get::<PersistId>(same.item)?.0)
}
