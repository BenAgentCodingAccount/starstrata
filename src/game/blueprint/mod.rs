//! Blueprints: a job planned on a tile, waiting for its materials, before
//! it becomes a [`ConstructionSite`] anyone can work on.
//!
//! A blueprint costs nothing to place. Its materials are brought to it and
//! left lying on or beside its tile (in **staging range**: same grid and
//! level, at most one step away), each stack claimed for it by a
//! [`ReservedFor`] naming the blueprint's `PersistId`. Nothing about them is
//! counted on the blueprint: what is staged, on its way and still missing is
//! worked out from the items themselves each time it is asked
//! ([`staged_counts`], [`in_transit_counts`], [`missing_materials`],
//! [`unclaimed_missing`]), so a stack taken away (which takes its claim off)
//! is missing again at once. Two blueprints side by side never count each
//! other's stacks: a claim names one.
//!
//! Once nothing is missing, [`try_promote_blueprint`] uses up exactly what
//! it needs, frees what is left over, and puts a site where it was. A
//! recipe may need more than one person can carry: several trips stage it.
//! [`cancel_blueprint`] frees its materials where they lie.
//!
//! Nothing places blueprints from play yet, nor promotes them: hauling will.
//! A person who carries the whole cost still places a site straight away
//! (`PlayerCommand::PlaceSite`).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::construction::{build_blocks, ConstructionSite, SiteAction, Structure};
use crate::game::crafting::parts::{as_part, machine_built, InstalledParts, PartWish};
use crate::game::defs::Defs;
use crate::game::facing::{can_face, planned_facing};
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::objects::build::tiles_of;
use crate::game::read;
use crate::game::reservations::ReservedFor;
use crate::game::world::TileKind;
use crate::game::world::{Item, PersistId, Position};

/// A planned job on the tile it stands on (its `Position`). Its `Heading`,
/// if it has one, is the way what it builds will face. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    /// What the site it becomes will do.
    pub action: SiteAction,
    /// What it takes, `(item kind, count)`: the action's cost when it was
    /// placed.
    pub required: Vec<(u16, u16)>,
    /// The components asked to be built in, by kind, each one of
    /// [`Self::required`] too: they are brought and waited for like the
    /// rest.
    pub parts: Vec<(u16, PartWish)>,
    /// Whether people bring its materials on their own, unasked (for
    /// hauling; nothing reads it yet).
    pub auto: bool,
}

impl Blueprint {
    /// Whether what is asked to be built in can be, for loading a save.
    pub(crate) fn has_sane_parts(&self, defs: &Defs) -> bool {
        let sockets = machine_built(defs, self.action).map_or(&[][..], |m| &m.parts);
        let known = |wish: PartWish| wish.material().is_none_or(|m| defs.item(m).is_some());
        self.parts.windows(2).all(|p| p[0].0 < p[1].0)
            && (self.parts.iter()).all(|&(kind, wish)| {
                sockets.contains(&kind) && known(wish) && self.required.contains(&(kind, 1))
            })
    }
}

/// Plan `action` at `at`. `None` (nothing placed) when the action can't be
/// done there (as for a site, [`crate::game::objects::site_options_at`] or
/// the wall fixture options of its side) or a blueprint or site is already
/// on the tile or on another tile of the object there.
pub fn place_blueprint(
    world: &mut World,
    grids: &Grids,
    at: Position,
    action: SiteAction,
    auto: bool,
) -> Option<Entity> {
    if !can_be_done(world, grids, at, action) || planned_for(world, at, action) {
        return None;
    }
    let required = action.cost(world.resource::<Defs>()).into_owned();
    let blueprint = Blueprint {
        action,
        required,
        parts: Vec::new(),
        auto,
    };
    Some(crate::game::spawn_with_id(world, (at, blueprint)))
}

/// [`place_blueprint`] for the player's own plan of something that turns:
/// it stands the way it was `turned`, or as it sits by itself
/// ([`crate::game::facing::planned_facing`]). `None` too when it can't
/// stand there that way.
pub fn place_turned(
    world: &mut World,
    grids: &Grids,
    at: Position,
    action: SiteAction,
    turned: Option<Heading>,
) -> Option<Entity> {
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    let defs = world.resource::<Defs>();
    let facing = planned_facing(defs, map, at.xy(), action, turned);
    if facing.is_some_and(|f| !can_face(defs, map, at.xy(), action, f)) {
        return None;
    }
    let blueprint = place_blueprint(world, grids, at, action, false)?;
    if let Some(facing) = facing {
        world.entity_mut(blueprint).insert(facing);
    }
    Some(blueprint)
}

/// Ask for `parts` to be built into what the blueprint `bp` builds; those
/// that don't go in it are left out.
pub fn ask_for_parts(world: &mut World, bp: Entity, parts: &[(u16, PartWish)]) {
    let Some(mut blueprint) = world.get::<Blueprint>(bp).cloned() else {
        return;
    };
    let machine = machine_built(world.resource(), blueprint.action);
    let sockets = machine.map_or(Vec::new(), |m| m.parts.clone());
    for &(kind, wish) in parts {
        let asked = blueprint.parts.iter().any(|p| p.0 == kind);
        if sockets.contains(&kind) && !asked {
            blueprint.parts.push((kind, wish));
            blueprint.required.push((kind, 1));
        }
    }
    blueprint.parts.sort_unstable();
    world.entity_mut(bp).insert(blueprint);
}

/// Whether the stack `item` will do for the blueprint `bp`, which needs some
/// of its kind.
pub(crate) fn suits(world: &World, bp: Entity, item: Item) -> bool {
    let parts = world.get::<Blueprint>(bp).map_or(&[][..], |b| &b.parts);
    let wish = parts.iter().find(|p| p.0 == item.item_type_id);
    wish.is_none_or(|(_, wish)| wish.suits(world.resource(), item.variant))
}

/// Whether `action` can be done at `at` as the tile is now.
pub(crate) fn can_be_done(world: &World, grids: &Grids, at: Position, action: SiteAction) -> bool {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    let map = &level.tile_map;
    let defs = world.resource::<Defs>();
    let builds = matches!(action, SiteAction::Build(_) | SiteAction::BuildMaterial(_));
    if builds && map.tile(at.x, at.y) == Some(TileKind::Space) {
        // Not where a ship docked there is.
        if crate::game::spacewalk::covered(grids, defs, at) {
            return false;
        }
        if action == SiteAction::Build(Structure::ShipFrame) {
            return crate::game::shipyard::fits(grids, defs, at);
        }
    }
    match action {
        SiteAction::Mount { side, .. } | SiteAction::Unmount { side } => {
            crate::game::fixtures::options(defs, map, at.x, at.y, side).contains(&action)
        }
        _ => {
            crate::game::subfloor::under_cover(map, at.x, at.y, action)
                || crate::game::objects::site_options_at(world, map, at).contains(&action)
        }
    }
}

/// Whether a blueprint or a site is on `at`, or on another tile of the
/// object there, or is for an object that will take it up.
pub fn planned(world: &World, at: Position) -> bool {
    any_planned(world, &crate::game::objects::site_tiles(world, at))
}

/// [`planned`], for any of the tiles `action` at `at` would take up.
pub fn planned_for(world: &World, at: Position, action: SiteAction) -> bool {
    match action {
        SiteAction::BuildObject(_) => {
            any_planned(world, &tiles_of(world.resource::<Defs>(), action, at))
        }
        _ => planned(world, at),
    }
}

/// Whether a blueprint or a site takes up any of `tiles`.
fn any_planned(world: &World, tiles: &[Position]) -> bool {
    let Some(defs) = world.get_resource::<Defs>() else {
        return false;
    };
    let on = |e: &bevy_ecs::world::EntityRef, action| {
        e.get::<Position>().is_some_and(|&p| {
            tiles.contains(&p) || tiles_of(defs, action, p).iter().any(|t| tiles.contains(t))
        })
    };
    read::with::<Blueprint>(world).any(|(e, b)| on(&e, b.action))
        || read::with::<ConstructionSite>(world).any(|(e, s)| on(&e, s.action))
}

/// The blueprint for `action` on the very tile `at`, if there is one.
pub fn waiting_for(world: &World, at: Position, action: SiteAction) -> Option<Entity> {
    read::with::<Blueprint>(world)
        .find(|(e, b)| b.action == action && e.get::<Position>() == Some(&at))
        .map(|(e, _)| e.id())
}

/// Whether an item at `item_pos` is staged for a blueprint at `bp_pos`:
/// on the same grid and level, at most one step away (not diagonally).
pub fn is_in_staging_range(item_pos: Position, bp_pos: Position) -> bool {
    (item_pos.grid, item_pos.z) == (bp_pos.grid, bp_pos.z)
        && item_pos.x.abs_diff(bp_pos.x) + item_pos.y.abs_diff(bp_pos.y) <= 1
}

/// What has been brought for the blueprint `bp_id` at `bp_pos` and left
/// there: stacks claimed for it, carried by nobody, lying in staging range.
/// `(kind, count)` by kind.
pub fn staged_counts(world: &World, bp_id: u64, bp_pos: Position) -> Vec<(u16, u16)> {
    tally(claimed(world, bp_id).filter(|c| {
        c.claim.hauler.is_none() && c.at.is_some_and(|at| is_in_staging_range(at, bp_pos))
    }))
}

/// What is on its way to the blueprint `bp_id`: stacks claimed for it that
/// someone carries. `(kind, count)` by kind.
pub fn in_transit_counts(world: &World, bp_id: u64) -> Vec<(u16, u16)> {
    tally(claimed(world, bp_id).filter(|c| c.claim.hauler.is_some()))
}

/// What the blueprint `bp` still needs staged before it can become a site.
/// Empty when nothing is missing, or `bp` is no blueprint.
pub fn missing_materials(world: &World, bp: Entity) -> Vec<(u16, u16)> {
    let Some((id, at, blueprint)) = blueprint_of(world, bp) else {
        return Vec::new();
    };
    less(&blueprint.required, &staged_counts(world, id, at))
}

/// What the blueprint `bp` still needs that nobody has brought or is
/// bringing: what a hauler should go and fetch.
pub fn unclaimed_missing(world: &World, bp: Entity) -> Vec<(u16, u16)> {
    let Some((id, at, blueprint)) = blueprint_of(world, bp) else {
        return Vec::new();
    };
    let staged = less(&blueprint.required, &staged_counts(world, id, at));
    less(&staged, &in_transit_counts(world, id))
}

/// Take the blueprint `bp` away: every stack claimed for it is freed where
/// it is, nothing is lost.
pub fn cancel_blueprint(world: &mut World, bp: Entity) {
    if let Some(id) = world.get::<PersistId>(bp).map(|p| p.0) {
        free_claims(world, id);
    }
    if world.get::<Blueprint>(bp).is_some() {
        world.despawn(bp);
    }
}

/// Turn the blueprint `bp` into a site once nothing is missing, the job
/// can still be done there, and nobody stands where what it builds would
/// block: its staged materials are used up (exactly what it needs, the
/// lowest `PersistId` stacks first; the rest freed where they lie), and a
/// site with no progress takes its place. Returns the site.
pub fn try_promote_blueprint(world: &mut World, grids: &Grids, bp: Entity) -> Option<Entity> {
    let (id, at, blueprint) = blueprint_of(world, bp)?;
    if !missing_materials(world, bp).is_empty() || !can_be_done(world, grids, at, blueprint.action)
    {
        return None;
    }
    let defs = world.resource::<Defs>();
    if blocks(defs, blueprint.action) {
        let tiles = tiles_of(defs, blueprint.action, at);
        if (tiles.into_iter()).any(|t| crate::game::systems::person_at(world, t)) {
            return None;
        }
    }
    let parts = staged_parts(world, id, at, &blueprint.parts);
    use_up(world, id, at, &blueprint.required);
    free_claims(world, id);
    let facing = world.get::<Heading>(bp).copied();
    world.despawn(bp);
    let site = ConstructionSite {
        action: blueprint.action,
        progress: 0,
    };
    let site = crate::game::spawn_with_id(world, (at, site));
    if let Some(facing) = facing {
        world.entity_mut(site).insert(facing);
    }
    if !parts.0.is_empty() {
        world.entity_mut(site).insert(parts);
    }
    Some(site)
}

/// Whether what `action` builds blocks its tile when done.
pub(crate) fn blocks(defs: &Defs, action: SiteAction) -> bool {
    match action {
        SiteAction::Build(structure) => build_blocks(defs.structure(structure).becomes),
        SiteAction::BuildMaterial(id) => defs.material(id).is_some_and(|m| build_blocks(m.of)),
        SiteAction::BuildObject(kind) => defs.decoration(kind).is_some_and(|d| !d.walkable),
        SiteAction::Repair(repair) => build_blocks(repair.of),
        _ => false,
    }
}

/// The stacks staged for `id` at `at`, lowest `PersistId` first.
fn staged(world: &World, id: u64, at: Position) -> Vec<Claimed> {
    let mut staged: Vec<Claimed> = claimed(world, id)
        .filter(|c| c.claim.hauler.is_none() && c.at.is_some_and(|p| is_in_staging_range(p, at)))
        .collect();
    staged.sort_by_key(|c| c.id);
    staged
}

/// The components [`use_up`] will take for `parts` of those staged for `id`
/// at `at`: the very ones that are built in.
fn staged_parts(world: &World, id: u64, at: Position, parts: &[(u16, PartWish)]) -> InstalledParts {
    let staged = staged(world, id, at);
    let part = |&(kind, _): &(u16, PartWish)| {
        let stack = staged.iter().find(|c| c.kind == kind)?;
        as_part(world, stack.item)
    };
    InstalledParts(parts.iter().filter_map(part).collect())
}

/// Use up `required` from the stacks staged for `id` at `at`, lowest
/// `PersistId` first, splitting the last stack of a kind when it has more.
fn use_up(world: &mut World, id: u64, at: Position, required: &[(u16, u16)]) {
    let staged = staged(world, id, at);
    for &(kind, count) in required {
        let mut need = count;
        for stack in staged.iter().filter(|c| c.kind == kind) {
            if need == 0 {
                break;
            }
            let take = need.min(stack.count);
            if let Some(part) = crate::game::items::split_item_stack(world, stack.item, take) {
                crate::game::equipment::despawn_tree(world, part);
            }
            need -= take;
        }
    }
}

/// Free every stack claimed for `id`.
fn free_claims(world: &mut World, id: u64) {
    let items: Vec<Entity> = claimed(world, id).map(|c| c.item).collect();
    for item in items {
        world.entity_mut(item).remove::<ReservedFor>();
    }
}

/// An item stack claimed for a blueprint.
struct Claimed {
    item: Entity,
    id: u64,
    kind: u16,
    count: u16,
    at: Option<Position>,
    claim: ReservedFor,
}

/// Every item stack claimed for `id`.
fn claimed(world: &World, id: u64) -> impl Iterator<Item = Claimed> + '_ {
    read::with::<ReservedFor>(world)
        .filter(move |(_, c)| c.owner == id)
        .filter_map(|(e, &claim)| {
            let item = e.get::<Item>()?;
            Some(Claimed {
                item: e.id(),
                id: e.get::<PersistId>().map_or(u64::MAX, |p| p.0),
                kind: item.item_type_id,
                count: item.stack_count,
                at: e.get::<Position>().copied(),
                claim,
            })
        })
}

/// The counts of `stacks`, summed by kind.
fn tally(stacks: impl Iterator<Item = Claimed>) -> Vec<(u16, u16)> {
    let mut out: Vec<(u16, u16)> = Vec::new();
    for c in stacks {
        match out.iter_mut().find(|(k, _)| *k == c.kind) {
            Some((_, n)) => *n = n.saturating_add(c.count),
            None => out.push((c.kind, c.count)),
        }
    }
    out.sort_unstable();
    out
}

/// `want` less `have`, kind by kind; what is left over, in `want`'s order.
fn less(want: &[(u16, u16)], have: &[(u16, u16)]) -> Vec<(u16, u16)> {
    want.iter()
        .filter_map(|&(kind, n)| {
            let got = have.iter().find(|(k, _)| *k == kind).map_or(0, |(_, g)| *g);
            let left = n.saturating_sub(got);
            (left > 0).then_some((kind, left))
        })
        .collect()
}

/// The blueprint `bp`: its `PersistId`, its tile and itself.
fn blueprint_of(world: &World, bp: Entity) -> Option<(u64, Position, Blueprint)> {
    let blueprint = world.get::<Blueprint>(bp)?.clone();
    Some((
        world.get::<PersistId>(bp)?.0,
        *world.get::<Position>(bp)?,
        blueprint,
    ))
}

pub mod designate;

#[cfg(test)]
mod tests;
