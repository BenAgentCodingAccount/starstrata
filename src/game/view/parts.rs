//! What is fitted into a machine and what could be, for the look window, its
//! console and the menus; and sending someone to fit it
//! ([`crate::game::crafting::parts`]).

use std::cmp::Reverse;

use bevy_ecs::entity::Entity;

use super::crafting::{told, Seen};
use super::resources::each_stack;
use crate::game::construction::SiteAction;
use crate::game::crafting::parts::{
    as_part, effects_of, machine_at, machine_built, parts_of, takes, worth, InstalledPart,
    InstalledParts, PartWish,
};
use crate::game::crafting::{name_of, variant_of, ItemVariants, VariantRecord};
use crate::game::defs::{Stat, PLAIN};
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::{carried, find_by_id};
use crate::game::equipment::outside::place_of;
use crate::game::pawn_orders::{can_do, closest_first, PawnOrder};
use crate::game::persist_index::by_id;
use crate::game::reservations::ReservedFor;
use crate::game::world::{Item, PersistId, PlayerCommand, Position};

/// Room for one kind of part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socket {
    /// What the kind is called.
    pub kind: String,
    pub part: Option<Fitted>,
}

/// A part in its socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fitted {
    pub name: String,
    /// How good it is; `None` for a plain one.
    pub made: Option<VariantRecord>,
}

/// A machine's sockets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartsView {
    pub sockets: Vec<Socket>,
    /// What they do: a stat and its multiplier, in 1/1000.
    pub changes: Vec<(Stat, u32)>,
}

/// A multiplier as what it adds or takes: "+24%", "-8%".
pub fn change_text(stat: Stat, permille: u32) -> String {
    let change = (i64::from(permille) - i64::from(PLAIN)) as f64 / 10.0;
    format!("{} {:+}%", stat.name(), change.round() as i64)
}

impl PartsView {
    /// What they do, in one line; `None` when it is nothing.
    pub fn does(&self) -> Option<String> {
        let each = self.changes.iter().map(|&(s, m)| change_text(s, m));
        let all: Vec<String> = each.collect();
        (!all.is_empty()).then(|| all.join(", "))
    }

    /// A line for each socket, `seen` that way, and what they do.
    pub fn lines(&self, seen: Seen) -> Vec<String> {
        let sockets = self.sockets.iter().map(|socket| {
            let Some(part) = &socket.part else {
                return format!("Room for a better {}", socket.kind);
            };
            match part.made.as_ref().and_then(|made| told(made, seen)) {
                Some(like) => format!("Fitted: {}, {like}", part.name),
                None => format!("Fitted: {}", part.name),
            }
        });
        sockets.chain(self.does()).collect()
    }
}

/// A part that could go into a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartChoice {
    /// What it is called and does.
    pub label: String,
    /// The `PersistId` of a stack of it.
    pub item: u64,
    /// Whether one of those asked about has it on them.
    pub at_hand: bool,
}

impl GameEngine {
    /// The sockets of the machine at `at`, or of the one going up there.
    pub fn parts_view(&self, at: Position) -> Option<PartsView> {
        let world = &self.ecs;
        let (machine, def) = machine_at(world, self.grids(), at)?;
        let parts = parts_of(world, self.grids(), machine);
        let fitted = |part: InstalledPart| {
            let variant = part.variant;
            let item = Item {
                variant,
                ..self.defs().new_item(part.item, 1)
            };
            Fitted {
                name: name_of(world, item),
                made: variant_of(world, item).cloned(),
            }
        };
        let sockets = def.parts.iter().map(|&kind| {
            let part = parts.and_then(|p| p.get(kind)).map(fitted);
            let kind = self.defs().item_name(kind).to_string();
            Socket { kind, part }
        });
        let does = effects_of(def, world.resource(), parts);
        let changes = does.into_iter().map(|(s, m)| (s, m.max(0) as u32));
        Some(PartsView {
            sockets: sockets.collect(),
            changes: changes.collect(),
        })
    }

    /// The best component `who` has on them, of kind `part` and as `wish`
    /// says, for the machine `action` builds: its `PersistId`.
    pub fn carried_part(
        &self,
        who: Entity,
        action: SiteAction,
        (part, wish): (u16, PartWish),
    ) -> Option<u64> {
        let effects = &machine_built(self.defs(), action)?.effects;
        let variants: &ItemVariants = self.ecs.resource();
        let all = carried(&self.ecs, who).into_iter().filter_map(|held| {
            let item = self.ecs.get::<Item>(held.item)?;
            let suits = item.item_type_id == part && wish.suits(variants, item.variant);
            let id = self.ecs.get::<PersistId>(held.item)?.0;
            suits.then(|| (worth(variants, effects, part, item.variant), Reverse(id)))
        });
        all.max().map(|(_, Reverse(id))| id)
    }

    /// The parts that could go into the machine at `at`: what `who` have on
    /// them and, unless `carried_only`, what lies about unclaimed. One of
    /// each, by kind and then name.
    pub fn part_choices(
        &self,
        at: Position,
        who: &[Entity],
        carried_only: bool,
    ) -> Vec<PartChoice> {
        let world = &self.ecs;
        let grids = self.grids();
        let Some((_, def)) = machine_at(world, grids, at) else {
            return Vec::new();
        };
        if !grids.get(at.grid).is_some_and(|g| g.owner.is_player()) {
            return Vec::new();
        }
        // The lowest number of each, theirs before any other.
        let mut found: std::collections::BTreeMap<InstalledPart, (bool, u64)> = Default::default();
        let mut offer = |item: Entity, away: bool| {
            let Some(part) = as_part(world, item).filter(|p| def.parts.contains(&p.item)) else {
                return;
            };
            let Some(id) = world.get::<PersistId>(item).map(|id| id.0) else {
                return;
            };
            if takes(world, grids, at, part) && world.get::<ReservedFor>(item).is_none() {
                let best = found.entry(part).or_insert((away, id));
                *best = (*best).min((away, id));
            }
        };
        for &person in who {
            for held in carried(world, person) {
                offer(held.item, false);
            }
        }
        if !carried_only {
            each_stack(world, grids, |stack| {
                if place_of(world, stack.item).is_some() {
                    offer(stack.item, true);
                }
            });
        }
        let choices = found.into_iter().map(|(part, (away, id))| {
            let stack = self.defs().new_item(part.item, 1);
            let variant = part.variant;
            let name = name_of(world, Item { variant, ..stack });
            let alone = InstalledParts(vec![part]);
            let does = effects_of(def, world.resource(), Some(&alone));
            let does = does.iter().map(|(&s, &m)| change_text(s, m.max(0) as u32));
            let does: Vec<String> = does.collect();
            let label = match does.is_empty() {
                true => name,
                false => format!("{name} ({})", does.join(", ")),
            };
            PartChoice {
                label,
                item: id,
                at_hand: !away,
            }
        });
        choices.collect()
    }

    /// Fitting what the possessed person carries into the machine at `at`,
    /// for [`Self::jobs_by_hand`].
    pub(super) fn fits_by_hand(&self, who: Entity, at: Position) -> Vec<(String, PlayerCommand)> {
        let choices = self.part_choices(at, &[who], true);
        let row = |c: PartChoice| {
            let command = PlayerCommand::Fit { item: c.item };
            (format!("Fit the {}", c.label), command)
        };
        choices.into_iter().map(row).collect()
    }

    /// Have one of `selected` fit one of the stack `item` into the machine
    /// at `at`: whoever carries it, else the closest to it who can fetch it.
    /// Returns who, or why nobody does.
    pub fn order_fit(
        &mut self,
        selected: &[Entity],
        at: Position,
        item: u64,
        append: bool,
    ) -> Result<Entity, &'static str> {
        const GONE: &str = "It is gone";
        const NO_WAY: &str = "Nobody selected can get there";
        let stack = by_id(&self.ecs, item).ok_or(GONE)?;
        let part = as_part(&self.ecs, stack).ok_or(GONE)?;
        let fit = PawnOrder::Fit { item, part, at };
        let has = |&&who: &&Entity| find_by_id(&self.ecs, who, item).is_some();
        if let Some(&who) = selected.iter().find(has) {
            return self.give(who, fit, append).then_some(who).ok_or(NO_WAY);
        }
        let from = self.item_at(item).ok_or(GONE)?;
        let fetch = PawnOrder::PickUp { item, from };
        let there = closest_first(&self.ecs, selected, at);
        let mut able = closest_first(&self.ecs, selected, from);
        able.retain(|who| there.contains(who));
        if able.is_empty() {
            return Err(NO_WAY);
        }
        let mut able = able.into_iter();
        let who = able.find(|&who| can_do(&self.ecs, who, fetch));
        let who = who.ok_or("Nobody selected has room for it")?;
        let sent = self.give(who, fetch, append) && self.order(who, fit);
        sent.then_some(who).ok_or(NO_WAY)
    }
}
