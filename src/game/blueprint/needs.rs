//! What a blueprint needs: so many of what was chosen for each thing it asks
//! for, how much of that is brought or on its way, and what is set aside for
//! it wherever it lies.

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{blueprint_of, claimed, free_claims, staged, Blueprint, Claimed, Claims};
use crate::game::building::MadeOf;
use crate::game::construction::SiteAction;
use crate::game::crafting::parts::fitted_at;
use crate::game::crafting::parts::{InstalledPart, InstalledParts};
use crate::game::crafting::Ware;
use crate::game::defs::Defs;
use crate::game::equipment::stock;
use crate::game::fabricator::Pick;
use crate::game::grid::Grids;
use crate::game::objects::object_at;
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::workplace::level_of;
use crate::game::world::{Item, PersistId, Position};

/// So many of one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Need {
    /// The kind the cost names, or the kind of component.
    pub of: u16,
    /// What was chosen for it. Nothing else will do.
    pub pick: Pick,
    /// None for a component that is in the machine already.
    pub count: u16,
    /// Whether it is a component to be built in.
    pub part: bool,
    /// It is still to be made, and becomes a [`Pick::This`] then: there is
    /// nothing to bring yet.
    pub coming: bool,
}

impl Need {
    /// Whether it can be, for loading a save.
    pub(super) fn is_sane(&self, defs: &Defs) -> bool {
        defs.item(self.pick.item()).is_some() && (self.count > 0 || self.part)
    }
}

/// What `action` at `at` needs where nobody chose: the plain kinds of its
/// cost, and for a repair more of what the thing is made of, of any grade.
pub fn usual(world: &World, grids: &Grids, at: Position, action: SiteAction) -> Vec<Need> {
    let defs = world.resource::<Defs>();
    let object;
    let made: Option<&MadeOf> = match action {
        SiteAction::Repair(_) => level_of(grids, at).and_then(|l| l.tile_map.made_top(at.x, at.y)),
        SiteAction::RepairObject(_) => {
            object = object_at(world, at);
            object.and_then(|o| world.get(o.entity))
        }
        _ => None,
    };
    let need = |ask: crate::game::building::Ask| Need {
        of: ask.of,
        pick: Pick::Any(made.map_or(ask.of, |m| m.ware(ask.of).item)),
        // Nothing is changed unasked.
        count: match action {
            SiteAction::Refit(_) => 0,
            _ => ask.slot.count,
        },
        part: ask.part,
        coming: false,
    };
    defs.build_asks(action).into_iter().map(need).collect()
}

/// What doing `action` at `at` takes: what the plan for it there says, if
/// one waits, else the usual.
pub fn needs_at(world: &World, grids: &Grids, at: Position, action: SiteAction) -> Vec<Need> {
    let mut plans = read::with::<Blueprint>(world);
    let plan = plans.find(|(e, b)| b.action == action && e.get::<Position>() == Some(&at));
    match plan {
        Some((_, plan)) => plan.needs.clone(),
        None => usual(world, grids, at, action),
    }
}

/// Whether `who` carries all of `needs`: what two of them take counts for
/// one only.
pub fn affords(world: &World, who: Entity, needs: &[Need]) -> bool {
    needs.iter().all(|need| {
        let same = needs.iter().filter(|n| n.pick == need.pick);
        let count: u32 = same.map(|n| u32::from(n.count)).sum();
        stock::count_pick(world, who, need.pick) >= count
    })
}

/// Have `needs`, of `action` at `at`, be of `picks`: of a machine's parts
/// only those it has not. [`Pick::Any`] leaves a socket as it is. Those
/// numbered in `coming` are still to be made, whatever is picked.
pub fn set_picks(
    world: &World,
    grids: &Grids,
    (at, action): (Position, SiteAction),
    needs: &mut [Need],
    (picks, coming): (&[Pick], &[usize]),
) {
    let refit = matches!(action, SiteAction::Refit(_));
    let now = fitted_at(world, grids, at).filter(|_| refit);
    let is_in = |ware: Ware| {
        let part = now.and_then(|parts| parts.get(ware.item));
        part.is_some_and(|p| p.variant == ware.variant)
    };
    for (i, (need, &pick)) in needs.iter_mut().zip(picks).enumerate() {
        (need.pick, need.coming) = (pick, false);
        if need.part && coming.contains(&i) {
            (need.pick, need.coming, need.count) = (Pick::Any(need.of), true, 1);
        } else if refit {
            let change = matches!(pick, Pick::This(ware) if !is_in(ware));
            need.count = u16::from(change);
        }
    }
}

/// Have the blueprint `bp` take `picks`, one for each thing it asks for in
/// their order ([`Defs::build_asks`]). What was brought and is not wanted
/// any more is freed where it lies. New parts that are none take the plan
/// away. Whether they were taken.
pub fn choose(
    world: &mut World,
    grids: &Grids,
    bp: Entity,
    (picks, coming): (&[Pick], &[usize]),
) -> bool {
    let Some((id, at, blueprint)) = blueprint_of(world, bp) else {
        return false;
    };
    if blueprint.needs.len() != picks.len() {
        return false;
    }
    let (action, mut needs) = (blueprint.action, blueprint.needs.clone());
    set_picks(world, grids, (at, action), &mut needs, (picks, coming));
    if matches!(action, SiteAction::Refit(_)) && needs.iter().all(|n| n.count == 0) {
        super::cancel_blueprint(world, bp);
        return false;
    }
    if let Some(mut blueprint) = world.get_mut::<Blueprint>(bp) {
        if blueprint.needs != needs {
            blueprint.needs = needs;
            free_claims(world, id);
        }
    }
    true
}

/// Whether the plan with `PersistId` `id` waits for an `item` to be made.
pub fn awaits(world: &World, id: u64, item: u16) -> bool {
    let plan = by_id(world, id).and_then(|bp| world.get::<Blueprint>(bp));
    plan.is_some_and(|b| b.needs.iter().any(|n| n.coming && n.of == item))
}

/// `ware` was made for the plan with `PersistId` `id`: that is what it is to
/// be of.
pub fn came(world: &mut World, id: u64, ware: Ware) {
    let Some(mut plan) = by_id(world, id).and_then(|bp| world.get_mut::<Blueprint>(bp)) else {
        return;
    };
    let mut needs = plan.needs.iter_mut();
    if let Some(need) = needs.find(|n| n.coming && n.of == ware.item) {
        (need.pick, need.coming) = (Pick::This(ware), false);
    }
}

/// `needs` less what `there` is, each thing counted once.
pub(super) fn less(needs: &[Need], mut there: Vec<(Ware, u16)>) -> Vec<Need> {
    let left = needs.iter().filter_map(|&need| {
        let mut count = need.count;
        for (ware, n) in &mut there {
            if need.pick.takes(*ware) {
                let used = count.min(*n);
                count -= used;
                *n -= used;
            }
        }
        (count > 0).then_some(Need { count, ..need })
    });
    left.collect()
}

pub(super) fn wares<'a>(stacks: impl Iterator<Item = &'a Claimed>) -> Vec<(Ware, u16)> {
    let mut all: BTreeMap<Ware, u16> = BTreeMap::new();
    for stack in stacks {
        let n = all.entry(stack.ware).or_default();
        *n = n.saturating_add(stack.count);
    }
    all.into_iter().collect()
}

/// By kind.
fn tally(stacks: impl Iterator<Item = Claimed>) -> Vec<(u16, u16)> {
    let mut all: BTreeMap<u16, u16> = BTreeMap::new();
    for stack in stacks {
        let n = all.entry(stack.ware.item).or_default();
        *n = n.saturating_add(stack.count);
    }
    all.into_iter().collect()
}

/// What has been brought for the blueprint `bp_id` at `bp_pos` and left
/// there: stacks claimed for it, carried by nobody, lying in staging range.
/// `(kind, count)` by kind.
pub fn staged_counts(world: &World, bp_id: u64, bp_pos: Position) -> Vec<(u16, u16)> {
    tally(staged(world, bp_id, bp_pos).into_iter())
}

/// What is on its way to the blueprint `bp_id`: stacks claimed for it that
/// someone carries. `(kind, count)` by kind.
pub fn in_transit_counts(world: &World, bp_id: u64) -> Vec<(u16, u16)> {
    tally(claimed(world, bp_id).filter(|c| c.claim.hauler.is_some()))
}

/// What the blueprint `bp` still needs staged before it can become a site.
/// Empty when nothing is missing, or `bp` is no blueprint.
pub fn missing(world: &World, bp: Entity) -> Vec<Need> {
    let Some((id, at, blueprint)) = blueprint_of(world, bp) else {
        return Vec::new();
    };
    less(&blueprint.needs, wares(staged(world, id, at).iter()))
}

/// [`missing`], by kind: `(kind, count)`.
pub fn missing_materials(world: &World, bp: Entity) -> Vec<(u16, u16)> {
    let all = missing(world, bp).into_iter();
    all.map(|n| (n.pick.item(), n.count)).collect()
}

/// What the blueprint `bp` still needs that nobody has brought or is
/// bringing: what a hauler should go and fetch, and what is still to be
/// made.
pub fn unclaimed_missing(world: &World, bp: Entity) -> Vec<Need> {
    let Some((id, at, blueprint)) = blueprint_of(world, bp) else {
        return Vec::new();
    };
    let there = |c: &Claimed| c.claim.hauler.is_some() || c.is_staged(at);
    let there: Vec<Claimed> = claimed(world, id).filter(there).collect();
    less(&blueprint.needs, wares(there.iter()))
}

/// How many of `ware` a hauler should still bring to the blueprint `bp`.
pub fn wants(world: &World, bp: Entity, ware: Ware) -> u16 {
    let all = unclaimed_missing(world, bp).into_iter();
    let its = all.filter(|n| !n.coming && n.pick.takes(ware));
    its.map(|n| n.count).sum()
}

/// How many of each thing blueprints are still to be brought of just that:
/// set aside, though nobody has claimed it yet.
pub fn set_aside(world: &World, claims: &Claims) -> BTreeMap<Ware, u32> {
    let mut all = BTreeMap::new();
    for (bp, _) in read::with::<Blueprint>(world) {
        for need in claims.unclaimed_missing(world, bp.id()) {
            if let Pick::This(ware) = need.pick {
                *all.entry(ware).or_default() += u32::from(need.count);
            }
        }
    }
    all
}

/// All that is for blueprints: what is set aside, and what was claimed for
/// one already, wherever it is.
pub fn spoken_for(world: &World) -> BTreeMap<Ware, u32> {
    let claims = Claims::of(world);
    let mut all = set_aside(world, &claims);
    for (bp, _) in read::with::<Blueprint>(world) {
        let Some(id) = bp.get::<PersistId>() else {
            continue;
        };
        for stack in claims.of_plan(id.0) {
            *all.entry(stack.ware).or_default() += u32::from(stack.count);
        }
    }
    all
}

/// Use up `needs` from the stacks staged for `id` at `at`, lowest
/// `PersistId` first, splitting the last stack when it has more. Returns
/// what was used for each, one of the first stack.
pub(super) fn use_up(world: &mut World, id: u64, at: Position, needs: &[Need]) -> Vec<Ware> {
    let staged = staged(world, id, at);
    let mut used = Vec::with_capacity(needs.len());
    for need in needs {
        let (mut left, mut first) = (need.count, None);
        for stack in staged.iter().filter(|c| need.pick.takes(c.ware)) {
            // One before may have had some of it, or all.
            let there = world.get::<Item>(stack.item).map_or(0, |i| i.stack_count);
            let take = left.min(there);
            if take == 0 {
                continue;
            }
            first.get_or_insert(stack.ware);
            if let Some(part) = crate::game::items::split_item_stack(world, stack.item, take) {
                crate::game::equipment::despawn_tree(world, part);
            }
            left -= take;
        }
        used.push(first.unwrap_or(need.of.into()));
    }
    used
}

/// What something is made of with `used` for each of `needs`, and the
/// components that makes it with.
pub fn built_of(world: &World, needs: &[Need], used: &[Ware]) -> (MadeOf, InstalledParts) {
    let all = || needs.iter().zip(used);
    let made = all().filter(|(n, _)| !n.part).map(|(n, &w)| (n.of, w));
    let made = MadeOf::new(world.resource(), world.resource(), made);
    let parts = all().filter(|(n, _)| n.part);
    let mut parts: Vec<InstalledPart> = parts
        .map(|(_, w)| InstalledPart {
            item: w.item,
            variant: w.variant,
        })
        .collect();
    parts.sort_unstable();
    (made, InstalledParts(parts))
}
