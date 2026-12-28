//! Someone's medical sheet ([`GameEngine::body_sheet`]): what sits in each
//! socket and how well it works, what is ordered and what that waits for,
//! and the parts there are to put in ([`GameEngine::part_choices`]).

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;

use super::resources::each_stack;
use crate::game::allegiance::allegiance_of;
use crate::game::crafting::{self, Ware};
use crate::game::engine::GameEngine;
use crate::game::jobs::{waiting, Waiting};
use crate::game::medical::orders::orders_of;
use crate::game::medical::surgery::open_on;
use crate::game::medical::surgery::parts::{part_of, ware_part};
use crate::game::medical::{
    is_downed, Abilities, Body, MedicalOrder, Organ, OrganDamage, OrganPart, OrganStats,
};
use crate::game::names::full_name;
use crate::game::persist_index::by_id;
use crate::game::world::{Item, PersistId, Position};

/// One socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketRow {
    pub organ: Organ,
    /// What was put in it, by name; `None` for their own or nothing.
    pub fitted: Option<String>,
    pub missing: bool,
    pub grown: bool,
    /// How well it works now, in 1/1000 of a healthy human one.
    pub works: u32,
    /// How hurt it is, in 1/1000.
    pub harm: u32,
}

/// One order, and what it waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderRow {
    pub order: MedicalOrder,
    /// The part that goes in.
    pub part: Option<String>,
    pub why: Waiting,
}

/// The medical sheet of one person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodySheet {
    pub id: u64,
    pub name: String,
    pub dead: bool,
    pub abilities: Abilities,
    pub sockets: Vec<SocketRow>,
    pub orders: Vec<OrderRow>,
    /// The socket an operation is under way at.
    pub under_way: Option<Organ>,
}

/// Parts that are all the same, to put into a socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartRow {
    /// The nearest of them, by `PersistId`.
    pub item: u64,
    /// The item kind, for its picture.
    pub kind: u16,
    pub name: String,
    pub grown: bool,
    pub stats: OrganStats,
    /// How hurt it is, in 1/1000.
    pub harm: u32,
    pub have: u32,
    /// How far off the nearest is, in tiles.
    pub near: Option<u32>,
}

impl GameEngine {
    /// The medical sheet of the person `id`: any of the player's people, and
    /// the dead and helpless, whoever they were with.
    pub fn body_sheet(&self, id: u64) -> Option<BodySheet> {
        let who = by_id(&self.ecs, id)?;
        let body = self.ecs.get::<Body>(who)?;
        let ours = allegiance_of(&self.ecs, who).is_player();
        if !(ours || body.dead || is_downed(&self.ecs, who)) {
            return None;
        }
        let def = &self.defs().medical;
        let socket = |organ: Organ| {
            let part = body.socket(organ);
            SocketRow {
                organ,
                fitted: part.and_then(|p| p.ware).map(|w| w.name(&self.ecs)),
                missing: part.is_none(),
                grown: part.is_none_or(|p| p.grown),
                works: body.works(def, organ),
                harm: 1000 - body.organ_permille(def, organ),
            }
        };
        let why = waiting(&self.ecs, self.grids(), who);
        let orders = orders_of(&self.ecs, who).iter().zip(why);
        Some(BodySheet {
            id,
            name: full_name(&self.ecs, who),
            dead: body.dead,
            under_way: open_on(&self.ecs, who).map(|op| op.organ),
            abilities: body.abilities,
            sockets: Organ::ALL.map(socket).into(),
            orders: orders
                .map(|(&order, why)| OrderRow {
                    order,
                    part: self.part_name(order),
                    why,
                })
                .collect(),
        })
    }

    /// Everyone on the tile `at` with a medical sheet: id and name.
    pub fn patients_at(&self, at: Position) -> Vec<(u64, String)> {
        let there = crate::game::read::with::<Body>(&self.ecs);
        let mut found: Vec<u64> = there
            .filter(|(e, _)| e.get::<Position>() == Some(&at))
            .filter_map(|(e, _)| Some(e.get::<PersistId>()?.0))
            .collect();
        found.sort_unstable();
        let sheets = found.into_iter().filter_map(|id| self.body_sheet(id));
        sheets.map(|s| (s.id, s.name)).collect()
    }

    fn part_name(&self, order: MedicalOrder) -> Option<String> {
        let MedicalOrder::Install { item, .. } = order else {
            return None;
        };
        let item = self.ecs.get::<Item>(by_id(&self.ecs, item)?)?;
        Some(crafting::name_of(&self.ecs, *item))
    }

    /// The parts the player owns that fit `organ` of the person `id`, the
    /// best first, but for those meant for others already.
    pub fn part_choices(&self, id: u64, organ: Organ) -> Vec<PartRow> {
        let Some(who) = by_id(&self.ecs, id) else {
            return Vec::new();
        };
        let at = self.ecs.get::<Position>(who).copied();
        let def = &self.defs().medical;
        let most = def.organ(organ).max_damage.max(1);
        let meant = self.parts_meant();
        let mut all: BTreeMap<(Ware, u32), PartRow> = BTreeMap::new();
        let mut add = |entity: Entity, lies: Position| {
            let (Some(item), Some(id)) = (
                self.ecs.get::<Item>(entity),
                self.ecs.get::<PersistId>(entity),
            ) else {
                return;
            };
            let Some((kind, OrganPart { grown, stats, .. })) = part_of(&self.ecs, item) else {
                return;
            };
            if kind != organ.kind() || meant.contains(&id.0) {
                return;
            }
            let near = at.and_then(|at| self.tiles_to(at, lies));
            let damage = self.ecs.get::<OrganDamage>(entity).map_or(0, |d| d.0);
            let row = PartRow {
                item: id.0,
                kind: item.item_type_id,
                name: crafting::name_of(&self.ecs, *item),
                grown,
                stats,
                harm: (u64::from(damage.min(most)) * 1000 / u64::from(most)) as u32,
                have: 0,
                near,
            };
            let kept = all
                .entry((Ware::of(item), damage))
                .or_insert_with(|| row.clone());
            let far = |r: &PartRow| (r.near.is_none(), r.near, r.item);
            let have = kept.have + 1;
            if far(&row) < far(kept) {
                *kept = row;
            }
            kept.have = have;
        };
        each_stack(&self.ecs, self.grids(), |stack| add(stack.item, stack.at));
        let mut rows: Vec<PartRow> = all.into_values().collect();
        rows.sort_by_key(|r| (std::cmp::Reverse(r.now()), r.near, r.item));
        rows
    }

    /// Every item an order puts into someone.
    fn parts_meant(&self) -> Vec<u64> {
        let all = crate::game::read::with::<crate::game::medical::MedicalOrders>(&self.ecs);
        let items = all.flat_map(|(_, o)| o.0.iter()).filter_map(|o| match *o {
            MedicalOrder::Install { item, .. } => Some(item),
            _ => None,
        });
        items.collect()
    }

    /// How good the item kind and variant `ware` is as a part of a body.
    pub fn part_stats(&self, ware: Ware) -> Option<OrganStats> {
        ware_part(&self.ecs, ware).map(|(_, part)| part.stats)
    }

    /// What the possessed person's eyes are good for, in all and in the
    /// dark, in 1/1000.
    pub fn eyes(&self) -> (u16, u16) {
        let body = self.player().and_then(|p| self.ecs.get::<Body>(p));
        let abilities = body.map(|b| b.abilities).unwrap_or_default();
        (abilities.sight, abilities.night)
    }
}

impl PartRow {
    /// How well it would work now, in 1/1000.
    pub fn now(&self) -> u32 {
        u32::from(self.stats.works) * (1000 - self.harm) / 1000
    }
}
