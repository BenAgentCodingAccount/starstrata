//! What is fitted into a machine and what could be, for the look window, its
//! console and the menus
//! ([`crate::game::crafting::parts`]).

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;

use super::crafting::{told, Seen};
use crate::game::blueprint::planned;
use crate::game::construction::SiteAction;
use crate::game::crafting::parts::{
    as_part, effects_of, machine_at, parts_of, refit_at, takes, InstalledPart, InstalledParts,
};
use crate::game::crafting::{name_of, variant_of, VariantRecord};
use crate::game::defs::{Stat, PLAIN};
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::carried;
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

    /// The job of changing the parts of the player's machine at `at`, if it
    /// has sockets and nothing else is planned there.
    pub fn refit_at(&self, at: Position) -> Option<SiteAction> {
        let grid = self.grids().get(at.grid);
        grid.filter(|g| g.owner.is_player())?;
        refit_at(&self.ecs, self.grids(), at).filter(|&refit| match self.plan_at(at) {
            Some((_, plan)) => plan.action == refit,
            None => !planned(&self.ecs, at),
        })
    }

    /// Fitting what the possessed person carries into the machine at `at`,
    /// one of each kind and make, for [`Self::jobs_by_hand`].
    pub(super) fn fits_by_hand(&self, who: Entity, at: Position) -> Vec<(String, PlayerCommand)> {
        let world = &self.ecs;
        let grids = self.grids();
        let Some((_, def)) = machine_at(world, grids, at) else {
            return Vec::new();
        };
        if !grids.get(at.grid).is_some_and(|g| g.owner.is_player()) {
            return Vec::new();
        }
        let mut found: BTreeMap<InstalledPart, u64> = BTreeMap::new();
        for held in carried(world, who) {
            let part = as_part(world, held.item).filter(|p| def.parts.contains(&p.item));
            let id = world.get::<PersistId>(held.item).map(|id| id.0);
            let Some((part, id)) = part.zip(id) else {
                continue;
            };
            if takes(world, grids, at, part) && world.get::<ReservedFor>(held.item).is_none() {
                let least = found.entry(part).or_insert(id);
                *least = (*least).min(id);
            }
        }
        let row = |(part, item): (InstalledPart, u64)| {
            let stack = self.defs().new_item(part.item, 1);
            let variant = part.variant;
            let name = name_of(world, Item { variant, ..stack });
            let alone = InstalledParts(vec![part]);
            let does = effects_of(def, world.resource(), Some(&alone));
            let does = does.iter().map(|(&s, &m)| change_text(s, m.max(0) as u32));
            let does: Vec<String> = does.collect();
            let label = match does.is_empty() {
                true => format!("Fit the {name}"),
                false => format!("Fit the {name} ({})", does.join(", ")),
            };
            (label, PlayerCommand::Fit { item })
        };
        found.into_iter().map(row).collect()
    }
}
