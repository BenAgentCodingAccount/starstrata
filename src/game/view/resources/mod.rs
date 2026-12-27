//! What the player has, by kind of item, for the resource readout: what
//! lies in stockpiles and everything they own, each with how much of it is
//! spoken for. Worked out afresh when asked ([`GameEngine::resources`]),
//! never kept, saved or hashed.
//!
//! - Stockpiled: on a stockpile tile of one of the player's grids
//!   ([`crate::game::storage::stockpile`]), whatever the tile takes: loose,
//!   in its storage unit, or in a box there.
//! - Owned: that, everything else on the player's grids, and what the
//!   player's people hold and wear, wherever they stand. Never what lies on
//!   anyone else's grid (a derelict, docked or not), nor what a raider
//!   aboard carries.
//! - Reserved: claimed ([`ReservedFor`]) for a blueprint or a reactor, or
//!   what someone is on their way to fetch for one (a hauler claims a stack
//!   only once beside it). Being tidied onto a stockpile reserves nothing.
//!
//! Kinds are sorted into broad groups ([`ResourceGroup`]).

mod group;

pub use group::ResourceGroup;

use std::collections::{BTreeMap, HashMap};

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::allegiance_of;
use crate::game::crafting::grade::grade_of;
use crate::game::crafting::{variant_of, ItemVariants};
use crate::game::engine::GameEngine;
use crate::game::equipment::{carried, outside, Contents};
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::jobs::{JobAssignment, JobStage, STOCKPILE_OWNER};
use crate::game::people::people;
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::storage::stockpile::{filter_at, order};
use crate::game::world::{Item, PersistId, Position};

/// How many of a kind there are, and how many of those are spoken for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Amount {
    pub total: u32,
    /// Never more than `total`.
    pub reserved: u32,
}

impl Amount {
    /// How many are free to use.
    pub fn available(self) -> u32 {
        self.total - self.reserved
    }

    fn add(&mut self, count: u32, reserved: u32) {
        self.total += count;
        self.reserved += reserved;
    }
}

/// One kind of item and how much of it there is (none at all, too).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRow {
    /// The item kind's id.
    pub item: u16,
    pub name: String,
    pub stockpiled: Amount,
    pub owned: Amount,
    /// The same of each grade there is any of, the worst first; empty for
    /// what comes in no grades: `(grade, stockpiled, owned)`.
    pub grades: Vec<(u8, Amount, Amount)>,
}

/// A group of kinds, by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceCategory {
    pub group: ResourceGroup,
    pub rows: Vec<ResourceRow>,
}

/// A stack the player owns, and where it is (its container's or its
/// carrier's tile).
pub(super) struct Stack {
    pub(super) item: Entity,
    at: Position,
    stockpiled: bool,
}

/// Call `f` with every stack the player owns, in no fixed order: only sums
/// and minimums over them are the same after a load (AGENTS.md Rule #5).
pub(super) fn each_stack(world: &World, grids: &Grids, mut f: impl FnMut(Stack)) {
    let players = |at: &Position| grids.get(at.grid).is_some_and(|g| g.owner.is_player());
    let lying = |item, at| Stack {
        item,
        at,
        stockpiled: filter_at(grids, at).is_some(),
    };
    for (e, _) in read::with::<Item>(world) {
        if let Some(&at) = e.get::<Position>().filter(|p| players(p)) {
            f(lying(e.id(), at));
        }
    }
    // Storage units and boxes standing somewhere: what is in them.
    for (e, _) in read::with::<Contents>(world) {
        if let Some(&at) = e.get::<Position>().filter(|p| players(p)) {
            for inner in outside::inside(world, e.id()) {
                f(lying(inner.item, at));
            }
        }
    }
    for who in people(world).filter(|e| allegiance_of(world, e.id()).is_player()) {
        if let Some(&at) = who.get::<Position>() {
            for held in carried(world, who.id()) {
                f(Stack {
                    item: held.item,
                    at,
                    stockpiled: false,
                });
            }
        }
    }
}

/// How many of each kind of item the player owns, spoken for or not.
/// Lookups only.
pub fn owned_counts(world: &World, grids: &Grids) -> HashMap<u16, u32> {
    let mut counts = HashMap::new();
    each_stack(world, grids, |stack| {
        if let Some(item) = world.get::<Item>(stack.item) {
            *counts.entry(item.item_type_id).or_default() += u32::from(item.stack_count);
        }
    });
    counts
}

/// How many of each made thing the player owns, by its kind and the kind it
/// is mostly made of ([`crate::game::crafting`]). Lookups only.
pub fn owned_makes(world: &World, grids: &Grids) -> HashMap<(u16, u16), u32> {
    let mut counts = HashMap::new();
    each_stack(world, grids, |stack| {
        let item = world.get::<Item>(stack.item);
        let Some(item) = item.filter(|i| i.variant.is_some()) else {
            return;
        };
        if let Some(material) = variant_of(world, *item).and_then(|r| r.material) {
            let made = (item.item_type_id, material);
            *counts.entry(made).or_default() += u32::from(item.stack_count);
        }
    });
    counts
}

impl GameEngine {
    /// How many of each made thing the player owns, by its kind and what it
    /// is mostly made of.
    pub fn owned_by_material(&self) -> HashMap<(u16, u16), u32> {
        owned_makes(&self.ecs, self.grids())
    }
}

/// How many of each stack (by `PersistId`) someone is on their way to
/// fetch for a blueprint or a reactor. Lookups only.
fn being_fetched(world: &World) -> HashMap<u64, u32> {
    let mut fetched = HashMap::new();
    for (_, a) in read::with::<JobAssignment>(world) {
        let wanted = a
            .job
            .fetches()
            .filter(|&(owner, _)| owner != STOCKPILE_OWNER);
        if let Some((_, stack)) = wanted.filter(|_| a.stage == JobStage::Fetch) {
            *fetched.entry(stack).or_default() += u32::from(a.job.count());
        }
    }
    fetched
}

/// How many of the stack `item`, `count` strong, are spoken for.
fn reserved(world: &World, item: Entity, count: u32, fetched: &HashMap<u64, u32>) -> u32 {
    match world.get::<ReservedFor>(item) {
        Some(claim) if claim.owner != STOCKPILE_OWNER => count,
        Some(_) => 0,
        None => world
            .get::<PersistId>(item)
            .and_then(|id| fetched.get(&id.0))
            .map_or(0, |&n| n.min(count)),
    }
}

/// The stacks in the player's stockpiles nobody has a claim on, by
/// `PersistId`: what they can sell. Nothing with something in it.
pub(crate) fn for_sale(world: &World, grids: &Grids) -> Vec<Entity> {
    let fetched = being_fetched(world);
    let mut found: Vec<(u64, Entity)> = Vec::new();
    each_stack(world, grids, |stack| {
        let count = world.get::<Item>(stack.item);
        let count = count.map_or(0, |i| u32::from(i.stack_count));
        let free = reserved(world, stack.item, count, &fetched) == 0;
        let full = world.get::<Contents>(stack.item).is_some();
        let id = world.get::<PersistId>(stack.item);
        if let Some(id) = id.filter(|_| stack.stockpiled && free && !full) {
            found.push((id.0, stack.item));
        }
    });
    found.sort_unstable();
    found.into_iter().map(|(_, item)| item).collect()
}

impl GameEngine {
    /// What the player has of every kind of item there is, by category
    /// ([`ResourceGroup`] order), then item id.
    pub fn resources(&self) -> Vec<ResourceCategory> {
        let world = &self.ecs;
        let fetched = being_fetched(world);
        // By item kind. Looked up, never iterated.
        let mut amounts: HashMap<u16, (Amount, Amount)> = HashMap::new();
        let mut grades: BTreeMap<(u16, u8), (Amount, Amount)> = BTreeMap::new();
        let defs = self.defs();
        let variants = world.resource::<ItemVariants>();
        each_stack(&self.ecs, self.grids(), |stack| {
            let Some(item) = world.get::<Item>(stack.item) else {
                return;
            };
            let count = u32::from(item.stack_count);
            let taken = reserved(world, stack.item, count, &fetched);
            let add = |(stockpiled, owned): &mut (Amount, Amount)| {
                owned.add(count, taken);
                if stack.stockpiled {
                    stockpiled.add(count, taken);
                }
            };
            let kind = item.item_type_id;
            add(amounts.entry(kind).or_default());
            if defs.crafting.material(kind).is_some_and(|m| m.graded) {
                let grade = grade_of(variants, item.variant);
                add(grades.entry((kind, grade)).or_default());
            }
        });
        let mut categories = ResourceGroup::ALL.map(|group| ResourceCategory {
            group,
            rows: Vec::new(),
        });
        for def in &defs.items {
            let group = ResourceGroup::of(defs, def.id);
            let (stockpiled, owned) = amounts.get(&def.id).copied().unwrap_or_default();
            if let Some(category) = categories.iter_mut().find(|c| c.group == group) {
                category.rows.push(ResourceRow {
                    item: def.id,
                    name: def.name.clone(),
                    stockpiled,
                    owned,
                    grades: (grades.range((def.id, 0)..=(def.id, u8::MAX)))
                        .map(|(&(_, grade), &(stockpiled, owned))| (grade, stockpiled, owned))
                        .collect(),
                });
            }
        }
        for category in &mut categories {
            category.rows.sort_by_key(|r| r.item);
        }
        categories.into()
    }

    /// Where the nearest stack of `item` is to the point `from` of the view
    /// grid (in 1/65536 tiles): of those in stockpiles, or of all the player
    /// owns with `owned`. Those in the sector in view come first, then levels nearer the one in view, then
    /// tiles in a straight line, then `(grid, z, y, x)`.
    pub fn nearest_resource(
        &self,
        item: u16,
        owned: bool,
        from: (i64, i64),
    ) -> Option<(Position, u64)> {
        let (view, sector) = (self.view_grid().transform, self.view_grid().sector);
        let view_level = i32::from(view.level) + i32::from(self.view_z());
        let far = |at: Position| {
            let grid = self.grids().get(at.grid)?;
            let level = i32::from(grid.transform.level) + i32::from(at.z);
            let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
            let pose = grid.transform.relative_to(&view);
            let (x, y) = pose.to_parent(middle(at.x), middle(at.y));
            let (dx, dy) = (i128::from(x - from.0), i128::from(y - from.1));
            Some((
                grid.sector != sector,
                level.abs_diff(view_level),
                dx * dx + dy * dy,
                order(at),
            ))
        };
        let mut nearest = None;
        each_stack(&self.ecs, self.grids(), |stack| {
            let kind = self.ecs.get::<Item>(stack.item).map(|i| i.item_type_id);
            if kind != Some(item) || !(owned || stack.stockpiled) {
                return;
            }
            let Some(key) = far(stack.at) else {
                return;
            };
            let Some(id) = self.persist_id(stack.item) else {
                return;
            };
            let key = (key, id);
            if nearest.is_none_or(|(best, _)| key < best) {
                nearest = Some((key, (stack.at, id)));
            }
        });
        nearest.map(|(_, found)| found)
    }
}

#[cfg(test)]
mod tests;
