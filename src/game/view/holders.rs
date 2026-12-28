//! What a morgue tray, an incinerator or an ejection chute shows
//! ([`crate::game::remains::holder`]).

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::equipment::Equipment;
use crate::game::medical::is_downed;
use crate::game::names::full_name;
use crate::game::persist_index::by_id;
use crate::game::pull::Pulling;
use crate::game::remains::holder::{self, Kind, Slot};
use crate::game::remains::{is_dead, is_own};
use crate::game::world::{Item, Position};

/// One drawer, or the chamber of one of the others.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrawerView {
    /// The body in it.
    pub who: Option<String>,
    /// Whether they were one of the player's own.
    pub own: bool,
    /// The ticks they have been in it.
    pub lain: u64,
    /// What they still have on.
    pub wears: Vec<String>,
    /// The loose things in with them.
    pub things: Vec<String>,
}

/// One of them, and what could go into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolderView {
    pub kind: Kind,
    pub slots: Vec<DrawerView>,
    /// The drawer that is out.
    pub open: Option<u8>,
    /// The ticks its work still takes, of those it takes in all.
    pub left: Option<(u16, u16)>,
    /// Why it can't do its work now.
    pub fault: Option<&'static str>,
    /// What lies in front of it, or is pulled up to it: bodies first.
    pub before: Vec<String>,
    /// The enemy the player pulls, who lives and could be shot out.
    pub captive: Option<String>,
    /// How many bodies of others lie about the player's grids.
    pub strangers: usize,
}

impl GameEngine {
    /// The one at `at`, if it is one of those.
    pub(super) fn holder_view(&self, at: Position) -> Option<HolderView> {
        let world = &self.ecs;
        let (kind, front) = holder::front(self.grids(), at)?;
        let now = holder::holder(world, kind, at);
        let mut before: Vec<Entity> = holder::dead_at(world, front);
        before.extend(holder::things_at(world, front));
        let pulled = self.player().and_then(|p| world.get::<Pulling>(p));
        let pulled = pulled.and_then(|p| by_id(world, p.0));
        let captive = pulled.filter(|&e| !is_dead(world, e) && world.get::<Item>(e).is_none());
        let captive = captive.filter(|&e| !is_own(world, e) && is_downed(world, e));
        let dead = pulled.filter(|&e| is_dead(world, e) || world.get::<Item>(e).is_some());
        before.extend(dead.filter(|e| !before.contains(e)));
        Some(HolderView {
            kind,
            slots: now.slots.iter().map(|s| self.slot_view(s)).collect(),
            open: now.open,
            left: (kind != Kind::Drawers && now.left > 0)
                .then(|| (now.left, holder::run_ticks(world, kind))),
            fault: match kind {
                Kind::Drawers => None,
                _ => holder::can_run(self.grids(), kind, at).err(),
            },
            before: before.into_iter().map(|e| self.name_of(e)).collect(),
            captive: captive.map(|e| full_name(world, e)),
            strangers: crate::game::remains::strangers(world, self.grids()).len(),
        })
    }

    fn slot_view(&self, slot: &Slot) -> DrawerView {
        let world = &self.ecs;
        let body = slot.body.and_then(|id| by_id(world, id));
        let worn = body.and_then(|b| world.get::<Equipment>(b));
        let worn = worn.into_iter().flat_map(|e| e.filled());
        DrawerView {
            who: body.map(|b| full_name(world, b)),
            own: body.is_some_and(|b| is_own(world, b)),
            lain: self.tick_count().saturating_sub(slot.since),
            wears: worn.map(|(_, item)| self.name_of(item)).collect(),
            things: slot
                .things
                .iter()
                .filter_map(|&id| Some(self.name_of(by_id(world, id)?)))
                .collect(),
        }
    }

    /// The name of a person or an item.
    fn name_of(&self, what: Entity) -> String {
        match self.ecs.get::<Item>(what) {
            Some(item) => self.defs().item_name(item.item_type_id).to_string(),
            None => full_name(&self.ecs, what),
        }
    }
}
