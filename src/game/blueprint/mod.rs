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
//! What each thing it asks for is to be of is chosen when it is placed
//! ([`Need`], [`choose`]), and nothing else is brought.
//!
//! A person who carries the whole cost still places a site straight away
//! (`PlayerCommand::PlaceSite`).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::building::MadeOf;
use crate::game::construction::{build_blocks, ConstructionSite, SiteAction, Structure};
use crate::game::crafting::parts::InstalledParts;
use crate::game::crafting::Ware;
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
    /// What it takes, one for each thing it asks for
    /// ([`Defs::build_asks`]).
    pub needs: Vec<Need>,
    /// Whether people bring its materials on their own, unasked (for
    /// hauling; nothing reads it yet).
    pub auto: bool,
}

impl Blueprint {
    /// Whether what it needs can be, for loading a save.
    pub(crate) fn has_sane_needs(&self, defs: &Defs) -> bool {
        self.needs.iter().all(|n| n.is_sane(defs))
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
    let needs = needs::usual(world, grids, at, action);
    let blueprint = Blueprint {
        action,
        needs,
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

/// Whether `action` can be done at `at` as the tile is now.
pub(crate) fn can_be_done(world: &World, grids: &Grids, at: Position, action: SiteAction) -> bool {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    if let SiteAction::Refit(_) = action {
        return crate::game::crafting::parts::refit_at(world, grids, at) == Some(action);
    }
    let map = &level.tile_map;
    let defs = world.resource::<Defs>();
    // Whatever its shape, it goes where the plain one does.
    let action = action.plain();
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
            // Only an object's plan stands for more than its own tile.
            let object = matches!(action, SiteAction::BuildObject(_));
            tiles.contains(&p)
                || object && tiles_of(defs, action, p).iter().any(|t| tiles.contains(t))
        })
    };
    read::with::<Blueprint>(world).any(|(e, b)| on(&e, b.action))
        || read::with::<ConstructionSite>(world).any(|(e, s)| on(&e, s.action))
}

/// The blueprint for `action`, in whatever shape, on the very tile `at`, if
/// there is one.
pub fn waiting_for(world: &World, at: Position, action: SiteAction) -> Option<Entity> {
    read::with::<Blueprint>(world)
        .find(|(e, b)| b.action.plain() == action.plain() && e.get::<Position>() == Some(&at))
        .map(|(e, _)| e.id())
}

/// Whether an item at `item_pos` is staged for a blueprint at `bp_pos`:
/// on the same grid and level, at most one step away (not diagonally).
pub fn is_in_staging_range(item_pos: Position, bp_pos: Position) -> bool {
    (item_pos.grid, item_pos.z) == (bp_pos.grid, bp_pos.z)
        && item_pos.x.abs_diff(bp_pos.x) + item_pos.y.abs_diff(bp_pos.y) <= 1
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
    let action = blueprint.action;
    let mut needs = blueprint.needs.clone();
    if !missing_materials(world, bp).is_empty() || !can_be_done(world, grids, at, action) {
        return None;
    }
    let defs = world.resource::<Defs>();
    if blocks(defs, action) {
        let tiles = tiles_of(defs, action, at);
        if (tiles.into_iter()).any(|t| crate::game::systems::person_at(world, t)) {
            return None;
        }
    }
    needs.retain(|n| n.count > 0);
    let used = needs::use_up(world, id, at, &needs);
    let (made, parts) = needs::built_of(world, &needs, &used);
    free_claims(world, id);
    let facing = world.get::<Heading>(bp).copied();
    world.despawn(bp);
    let site = ConstructionSite {
        action,
        progress: 0,
    };
    let site = crate::game::spawn_with_id(world, (at, site));
    if let Some(facing) = facing {
        world.entity_mut(site).insert(facing);
    }
    set_up(world, site, made, parts);
    Some(site)
}

/// The building site `site` is of `made` and has `parts` in it.
pub(crate) fn set_up(world: &mut World, site: Entity, made: MadeOf, parts: InstalledParts) {
    if !made.is_plain() {
        world.entity_mut(site).insert(made);
    }
    if !parts.0.is_empty() {
        world.entity_mut(site).insert(parts);
    }
}

/// Whether what `action` builds blocks its tile when done.
pub(crate) fn blocks(defs: &Defs, action: SiteAction) -> bool {
    match action.plain() {
        SiteAction::Build(structure) => build_blocks(defs.structure(structure).becomes),
        SiteAction::BuildMaterial(id) => defs.material(id).is_some_and(|m| build_blocks(m.of)),
        SiteAction::BuildObject(kind) => defs.decoration(kind).is_some_and(|d| !d.walkable),
        SiteAction::Repair(repair) => build_blocks(repair.of),
        _ => false,
    }
}

/// The stacks staged for `id` at `at`, lowest `PersistId` first.
fn staged(world: &World, id: u64, at: Position) -> Vec<Claimed> {
    let mut staged: Vec<Claimed> = claimed(world, id).filter(|c| c.is_staged(at)).collect();
    staged.sort_by_key(|c| c.id);
    staged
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
    ware: Ware,
    count: u16,
    at: Option<Position>,
    claim: ReservedFor,
}

impl Claimed {
    /// Whether it lies by a blueprint at `at`, carried by nobody.
    fn is_staged(&self, at: Position) -> bool {
        self.claim.hauler.is_none() && self.at.is_some_and(|p| is_in_staging_range(p, at))
    }
}

/// Every item stack claimed for `id`.
fn claimed(world: &World, id: u64) -> impl Iterator<Item = Claimed> + '_ {
    all_claimed(world).filter(move |c| c.claim.owner == id)
}

/// Every item stack claimed for anything.
fn all_claimed(world: &World) -> impl Iterator<Item = Claimed> + '_ {
    read::with::<ReservedFor>(world).filter_map(|(e, &claim)| {
        let item = e.get::<Item>()?;
        Some(Claimed {
            item: e.id(),
            id: e.get::<PersistId>().map_or(u64::MAX, |p| p.0),
            ware: Ware::of(item),
            count: item.stack_count,
            at: e.get::<Position>().copied(),
            claim,
        })
    })
}

/// The blueprint `bp`: its `PersistId`, its tile and itself.
fn blueprint_of(world: &World, bp: Entity) -> Option<(u64, Position, &Blueprint)> {
    let blueprint = world.get::<Blueprint>(bp)?;
    Some((
        world.get::<PersistId>(bp)?.0,
        *world.get::<Position>(bp)?,
        blueprint,
    ))
}

mod claims;
pub mod designate;
mod needs;

pub use claims::Claims;
pub use needs::{
    affords, awaits, built_of, came, choose, in_transit_counts, missing, missing_materials,
    needs_at, set_aside, set_picks, spoken_for, staged_counts, unclaimed_missing, usual, wants,
    Need,
};

#[cfg(test)]
mod needs_tests;
#[cfg(test)]
mod tests;
