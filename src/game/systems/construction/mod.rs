//! Construction systems: placing, cancelling and working sites.

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::world::World;

use crate::game::activity::build as activity;
use crate::game::blueprint::{self, Blueprint, Need};
use crate::game::building::{paid, Layer, MadeOf, Wares};
use crate::game::construction::{
    apply_build, apply_material, build_blocks, deconstruct, ConstructionSite, SiteAction,
    Structure, SITE_WORK,
};
use crate::game::crafting::parts::{self, InstalledPart};
use crate::game::crafting::Ware;
use crate::game::engine::PossessedActor;
use crate::game::equipment::stock;
use crate::game::fabricator::Pick;
use crate::game::grid::Grids;
use crate::game::jobs::outside::way_in::shuts_out;
use crate::game::objects::build::{put_up, site_over, tiles_of};
use crate::game::orders::take_commands;
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::skills;
use crate::game::spawn_with_id;
use crate::game::systems::settle_changed_tile;
use crate::game::world::{
    Heading, PersistId, PlayerCommand, Position, TileKind, TileMap, WorkingOn,
};

/// `PlaceSite` system: places a construction site on the faced tile,
/// removing the build cost from the actor's inventory.
pub fn place_site_system(world: &mut World) {
    let places = |c: &PlayerCommand| {
        matches!(
            c,
            PlayerCommand::PlaceSite { .. }
                | PlayerCommand::PlaceTurned { .. }
                | PlayerCommand::PlaceMade { .. }
        )
    };
    for order in take_commands(world, places) {
        let (action, turned, picks) = match order.command {
            PlayerCommand::PlaceSite { action } => (action, None, Vec::new()),
            PlayerCommand::PlaceTurned { action, facing } => (action, Some(facing), Vec::new()),
            PlayerCommand::PlaceMade {
                action,
                facing,
                picks,
            } => (action, facing, picks.to_vec()),
            _ => continue,
        };
        with_grids(world, |world, grids| {
            place_site(world, grids, order.actor, action, turned, &picks)
        });
    }
}

/// `actor` places a site for `command` on the tile they face, what it
/// builds `turned` that way, of `picks` (one for each thing it asks for), or
/// where there are none of what a plan for it there says, or of the usual.
/// Lacking some of what was picked, they plan it, for them or others to
/// bring.
fn place_site(
    world: &mut World,
    grids: &Grids,
    actor: Entity,
    command: SiteAction,
    turned: Option<Heading>,
    picks: &[Pick],
) {
    let Some(player_pos) = world.get::<Position>(actor).copied() else {
        return;
    };
    let Some(facing) = world.get::<Heading>(actor).copied() else {
        return;
    };

    let Some((tx, ty)) = player_pos.faced(facing) else {
        return; // out of bounds: ignored, nothing changes
    };
    let here = player_pos.with_xy(tx, ty);
    let Some(level) = grids.get(here.grid).and_then(|g| g.level(here.z)) else {
        return;
    };

    // Action must be valid for this tile (or the object covering it),
    // or hang or take down a fixture on the player's side of it.
    let fixture_options =
        crate::game::fixtures::options(defs(world), &level.tile_map, tx, ty, facing.opposite());
    let options = crate::game::objects::site_options_at(world, &level.tile_map, here);
    if !options.contains(&command.plain())
        && !fixture_options.contains(&command)
        && !crate::game::subfloor::under_cover(&level.tile_map, tx, ty, command)
        && parts::refit_at(world, grids, here) != Some(command)
    {
        return;
    }

    let frame = command == SiteAction::Build(Structure::ShipFrame);
    if frame && !crate::game::shipyard::fits(grids, defs(world), here) {
        if world.get_resource::<PossessedActor>().and_then(|p| p.0) == Some(actor) {
            world.insert_resource(crate::game::systems::Notice(FRAME_PLACE));
        }
        return;
    }

    let stands = |facing| {
        crate::game::facing::can_face(defs(world), &level.tile_map, (tx, ty), command, facing)
    };
    if turned.is_some_and(|facing| !stands(facing)) {
        return;
    }

    // A site or a blueprint is already there, or on another tile of the
    // object there (one object, one job: a second site would take down the
    // floor under it once the first had taken it away). Carrying the whole
    // cost, a person places the site at once, with no blueprint first.
    // Nor does a blueprint for this very job stand in the way: it gives way
    // to the site.
    let waiting = crate::game::blueprint::waiting_for(world, here, command);
    if waiting.is_none() && crate::game::blueprint::planned_for(world, here, command) {
        return;
    }
    // One with no shape said takes that of the plan.
    let planned = waiting.and_then(|bp| world.get::<Blueprint>(bp));
    let command = match (command.shape(), planned) {
        (None, Some(plan)) => plan.action,
        _ => command,
    };

    // A person on the tile (or another it takes up) blocks placement. (An
    // object covering it allows only Deconstruct, checked above.)
    let tiles = tiles_of(defs(world), command, here);
    if someone_on(world, &tiles) {
        if world.get_resource::<PossessedActor>().and_then(|p| p.0) == Some(actor)
            && tiles.len() > 1
        {
            world.insert_resource(crate::game::systems::Notice(NO_ROOM));
        }
        return;
    }

    // A build or a mount costs its materials up front; taking
    // something down costs nothing.
    let planned = waiting.and_then(|bp| world.get::<Blueprint>(bp));
    let mut needs = match planned {
        Some(plan) => plan.needs.clone(),
        None => blueprint::usual(world, grids, here, command),
    };
    if picks.len() == needs.len() {
        blueprint::set_picks(world, grids, (here, command), &mut needs, (picks, &[]));
    }
    needs.retain(|n| n.count > 0);
    if needs.is_empty() && matches!(command, SiteAction::Refit(_)) {
        return; // it has all of that
    }
    if !blueprint::affords(world, actor, &needs) {
        if !picks.is_empty() {
            let plan =
                waiting.or_else(|| blueprint::place_turned(world, grids, here, command, turned));
            if let Some(plan) = plan {
                blueprint::choose(world, grids, plan, (picks, &[]));
            }
        }
        return;
    }
    let take = |need: &Need| stock::take_pick(world, actor, need.pick, need.count).ok();
    let used: Vec<Ware> = needs.iter().filter_map(take).collect();
    let (made, fitted) = blueprint::built_of(world, &needs, &used);
    // The plan it takes the place of says which way it faces.
    let mut turned = turned;
    if let Some(blueprint) = waiting {
        turned = turned.or(world.get::<Heading>(blueprint).copied());
        crate::game::blueprint::cancel_blueprint(world, blueprint);
    }

    // Spawn the site with progress 0.
    let site = spawn_with_id(
        world,
        (
            here,
            ConstructionSite {
                action: command,
                progress: 0,
            },
        ),
    );

    if let Some(facing) = turned {
        world.entity_mut(site).insert(facing);
    }
    blueprint::set_up(world, site, made, fitted);

    // Auto-start work: insert WorkingOn on the player, replacing any existing.
    world.entity_mut(actor).insert(WorkingOn(here));
}

/// `CancelSite` system: removes the site on the faced tile, refunding the
/// cost for a build site (overflow dropped on the player's tile).
pub fn cancel_site_system(world: &mut World) {
    for order in take_commands(world, |c| matches!(c, PlayerCommand::CancelSite)) {
        cancel_site(world, order.actor);
    }
}

/// `actor` cancels the site on the tile they face.
fn cancel_site(world: &mut World, actor: Entity) {
    let Some(player_pos) = world.get::<Position>(actor).copied() else {
        return;
    };
    let Some(facing) = world.get::<Heading>(actor).copied() else {
        return;
    };

    let Some((tx, ty)) = player_pos.faced(facing) else {
        return;
    };
    let faced = player_pos.with_xy(tx, ty);
    let here = site_over(world, faced).map_or(faced, |(_, at)| at);

    // Find the site on the faced tile.
    let mut site_entity = None;
    let mut site_action = None;
    let mut query = world.query::<(Entity, &ConstructionSite)>();
    for (entity, site) in query.iter(world) {
        if let Some(pos) = world.get::<Position>(entity) {
            if *pos == here {
                site_entity = Some(entity);
                site_action = Some(site.action);
            }
        }
    }

    let Some(site_entity) = site_entity else {
        return;
    };

    // Refund what placing the site cost (a build or a mount).
    if let Some(action) = site_action {
        let cost = paid(world.get(site_entity), &action.cost(defs(world)));
        refund_items(world, actor, player_pos, &cost);
    }

    // Remove the site, and what was fitted into it.
    let fitted = parts::lift(world, site_entity);
    world.entity_mut(site_entity).despawn();
    parts::give_back(world, actor, fitted.0);
}

/// Remove the construction site at `at`, if any, because its tile broke
/// under it. Returns the cost placing it took and the parts fitted into it,
/// for the caller to put down.
/// Whoever worked on it stops on their next tick ([`work_system`]).
pub(crate) fn clear_site(world: &mut World, at: Position) -> (Wares, Vec<InstalledPart>) {
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    let Some((entity, action)) = query
        .iter(world)
        .find(|(_, pos, _)| **pos == at)
        .map(|(entity, _, site)| (entity, site.action))
    else {
        return (Vec::new(), Vec::new());
    };
    let fitted = parts::lift(world, entity);
    let cost = paid(world.get(entity), &action.cost(defs(world)));
    world.entity_mut(entity).despawn();
    (cost, fitted.0)
}

/// `work_system`: each tick everyone with a [`WorkingOn`] works on the site
/// they face, in `PersistId` order, raising its progress by their rate at
/// that kind of work ([`skills::rate`]: higher for the one possessed).
/// Several on one site add up. The one whose work brings it to
/// [`SITE_WORK`] rolls for failure ([`skills::fails`]): failed, it loses
/// `fail_loses_pct` of its work (`skills.ron`) and the player is told.
/// Else the site finishes, unless the result blocks a tile someone still
/// stands on. A `Move` (handled by `movement_system`) removes `WorkingOn`
/// and keeps progress.
pub fn work_system(world: &mut World) {
    let mut query = world.query_filtered::<(Entity, &PersistId), With<WorkingOn>>();
    let mut working: Vec<(u64, Entity)> = query.iter(world).map(|(e, id)| (id.0, e)).collect();
    working.sort_unstable();
    for (_, who) in working {
        with_grids(world, |world, grids| {
            if would_shut_out(world, grids, who) {
                crate::game::jobs::abort(world, who);
                world.entity_mut(who).remove::<WorkingOn>();
            } else {
                work(world, grids, who);
            }
        });
    }
}

/// Whether the site `who` works on is about to be done, and somebody out
/// there would have no way in after: it waits, done to its last bit.
fn would_shut_out(world: &World, grids: &Grids, who: Entity) -> bool {
    let Some(&WorkingOn(at)) = world.get::<WorkingOn>(who) else {
        return false;
    };
    let sites = &mut read::with::<ConstructionSite>(world);
    let site = sites.find(|(e, _)| e.get::<Position>() == Some(&at));
    site.is_some_and(|(_, site)| {
        let work = skills::work_of(defs(world), site.action);
        site.progress
            .saturating_add(work_per_tick(world, who, work))
            >= SITE_WORK
            && shuts_out(world, grids, site.action, at)
    })
}

/// A tick of `actor`'s work on their site.
fn work(world: &mut World, grids: &mut Grids, actor: Entity) {
    let Some(player_pos) = world.get::<Position>(actor).copied() else {
        return;
    };
    let Some(facing) = world.get::<Heading>(actor).copied() else {
        return;
    };
    let Some(working_on) = world.get::<WorkingOn>(actor).copied() else {
        return; // not working on anything
    };
    let site_pos = working_on.0;
    let (wx, wy) = site_pos.xy();

    // The player must still face the site, from its own grid and level,
    // to make progress (after a fall to another level it waits).
    let faced = player_pos
        .faced(facing)
        .map(|(x, y)| player_pos.with_xy(x, y));
    if !faced.is_some_and(|f| crate::game::objects::build::faces(world, f, site_pos)) {
        return;
    }
    let Some(grid) = grids.get_mut(site_pos.grid) else {
        return;
    };
    // The same tile on the level beneath, if any: what a hole opens onto.
    let below = site_pos
        .z
        .checked_sub(1)
        .and_then(|z| grid.level(z))
        .and_then(|l| l.tile_map.tile(wx, wy));
    let Some(level) = grid.level_mut(site_pos.z) else {
        return;
    };
    let tile_map = &mut level.tile_map;

    // Find the site entity at (wx, wy).
    let mut site_entity = None;
    let mut site_progress = 0u16;
    let mut site_action = None;
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, pos, site) in query.iter(world) {
        if *pos == site_pos {
            site_entity = Some(entity);
            site_progress = site.progress;
            site_action = Some(site.action);
        }
    }

    let Some(site_entity) = site_entity else {
        // At a refinery or the like, which sees to its own work.
        let kind = tile_map.tile(wx, wy);
        if kind.is_some_and(crate::game::workplace::is_worked_at) {
            return;
        }
        // Site is gone: stop working, keep no progress on a missing site.
        let _ = world.entity_mut(actor).remove::<WorkingOn>();
        return;
    };

    let Some(action) = site_action else { return };

    // A finished site that must wait for its tile to clear stays at full
    // progress instead of counting past it.
    let work = skills::work_of(defs(world), action);
    let mut per_tick = work_per_tick(world, actor, work);
    if crate::game::subfloor::under_cover(tile_map, wx, wy, action) {
        per_tick = per_tick.div_ceil(2);
    }
    let mut new_progress = site_progress.saturating_add(per_tick).min(SITE_WORK);
    let reached = site_progress < SITE_WORK && new_progress == SITE_WORK;
    // What stands there, for the activity log: named before it changes.
    let was = reached.then(|| standing(world, tile_map, site_pos));
    let failed = reached && skills::fails(world, actor, work);
    if failed {
        let kept = 100 - u32::from(defs(world).skills.fail_loses_pct);
        new_progress = u16::try_from(u32::from(SITE_WORK) * kept / 100).unwrap_or(0);
        world.insert_resource(crate::game::systems::Notice(WORK_FAILED));
        activity::failed(world, actor, action, was.as_deref().unwrap_or_default());
    }
    if let Some(mut site) = world.get_mut::<ConstructionSite>(site_entity) {
        site.progress = new_progress;
    }

    // Work teaches, but standing by a site that waits doesn't.
    if site_progress < SITE_WORK {
        skills::practise(world, actor, work, skills::Amount::Tick);
    }
    if new_progress < SITE_WORK {
        return;
    }
    if reached {
        skills::practise(world, actor, work, skills::Amount::Done);
    }

    // Full progress: finish unless the result blocks a tile someone stands
    // on.
    let object = crate::game::objects::object_at(world, site_pos);
    let would_block = match action.plain() {
        SiteAction::Build(structure) => build_blocks(defs(world).structure(structure).becomes),
        SiteAction::BuildMaterial(id) => {
            defs(world).material(id).is_some_and(|m| build_blocks(m.of))
        }
        SiteAction::BuildObject(_) => true,
        // A whole window blocks where a broken one did not.
        SiteAction::Repair(repair) => tile_map.wreck(wx, wy).is_some() && build_blocks(repair.of),
        // Taking an object down never blocks a tile.
        SiteAction::Deconstruct if object.is_some() => false,
        SiteAction::Deconstruct => {
            let top = tile_map.tile(wx, wy).unwrap_or(TileKind::Floor);
            let has_subfloor = tile_map.has_subfloor(wx, wy);
            let kind = crate::game::construction::deconstruct_result_kind(
                defs(world),
                top,
                has_subfloor,
                crate::game::construction::bare_tile(tile_map.underlay(), below),
            );
            crate::game::world::blocks_movement(kind, None)
        }
        // A fixture or what is laid under the floor leaves its tile
        // walkable.
        SiteAction::Mount { .. }
        | SiteAction::Unmount { .. }
        | SiteAction::Lay(_)
        | SiteAction::TakeUp(_)
        | SiteAction::RepairObject(_)
        | SiteAction::Shaped(..)
        | SiteAction::Refit(_) => false,
    };

    let tiles = tiles_of(defs(world), action, site_pos);
    if would_block && someone_on(world, &tiles) {
        // Wait at full progress; finishes on the first tick the tile is clear.
        return;
    }

    let was = was.unwrap_or_else(|| standing(world, tile_map, site_pos));
    let fitted = parts::lift(world, site_entity);
    let made = world.get::<MadeOf>(site_entity).cloned();
    // An object waits too while its floor is broken or gone.
    if let SiteAction::BuildObject(kind) = action {
        if let Some(object) = put_up(world, grids, kind, site_pos) {
            if let Some(made) = made {
                world.entity_mut(object).insert(made);
            }
            activity::finished(world, actor, action, &was);
            world.entity_mut(site_entity).despawn();
            let _ = world.entity_mut(actor).remove::<WorkingOn>();
            parts::built(world, grids, site_pos, fitted);
        } else if !fitted.0.is_empty() {
            world.entity_mut(site_entity).insert(fitted);
        }
        return;
    }
    activity::finished(world, actor, action, &was);
    let turned = world.get::<Heading>(site_entity).copied();
    match (action, object) {
        (SiteAction::Deconstruct, Some(object)) => {
            remove_object(world, actor, player_pos, object, site_pos);
            crate::game::objects::rebuild_blocked(world, grids);
        }
        _ => finish_site(
            world,
            tile_map,
            actor,
            (player_pos, facing, turned),
            (wx, wy),
            below,
            (action, &made.unwrap_or_default()),
        ),
    }
    parts::built(world, grids, site_pos, fitted);
    let _ = world.entity_mut(actor).remove::<WorkingOn>();
}

/// Whether a person stands on any of `tiles`.
fn someone_on(world: &mut World, tiles: &[Position]) -> bool {
    (tiles.iter()).any(|&t| crate::game::systems::person_at(world, t))
}

/// What the player is told when they begin a ship's frame elsewhere.
const FRAME_PLACE: &str = "A ship frame goes outside a free airlock, with room for it";

/// What the player is told when they stand where a big thing would go.
const NO_ROOM: &str = "Someone is in the way: it takes up more than one tile";

/// What stands on the tile at `at` of `map`: the object there, else the
/// tile (what a wreck was).
fn standing(world: &World, map: &TileMap, at: Position) -> String {
    let defs = defs(world);
    if let Some(object) = crate::game::objects::object_at(world, at) {
        return defs
            .decoration(object.kind)
            .map_or(String::new(), |d| d.name.clone());
    }
    let kind = map.wreck(at.x, at.y).map(|w| w.was);
    let kind = kind.or_else(|| map.tile(at.x, at.y));
    let material = map.material(at.x, at.y);
    kind.map_or(String::new(), |k| {
        defs.tile_name_of(k, material).to_string()
    })
}

/// What the player is told when finishing a site fails.
pub const WORK_FAILED: &str = "The work failed: some of it is lost";

/// How much work `actor` does on a site of `work` in a tick (at least 1).
fn work_per_tick(world: &World, actor: Entity, work: skills::Work) -> u16 {
    u16::try_from(skills::rate(world, actor, work))
        .unwrap_or(u16::MAX)
        .max(1)
}

/// Finish a site at full progress: apply the tile change (a built thing with
/// a heading faces the way it was `turned`, else its front toward the builder), give a storage tile its unit or
/// empty a removed one ([`crate::game::storage::sync_tile`]), move items
/// off a tile that becomes Wall or Space, refund a deconstruct, then
/// remove the site.
/// `below` is the same tile on the level beneath, if any: a deconstruct
/// that takes the last floor off leaves Open over it
/// ([`crate::game::construction::bare_tile`]).
fn finish_site(
    world: &mut World,
    tile_map: &mut TileMap,
    actor: bevy_ecs::entity::Entity,
    (player_pos, facing, turned): (Position, Heading, Option<Heading>),
    (wx, wy): (u16, u16),
    below: Option<TileKind>,
    (action, made): (SiteAction, &MadeOf),
) {
    // What it is made of goes with the layer it is now the top of.
    let keep = |tile_map: &mut TileMap| {
        let layer = tile_map.tile(wx, wy).and_then(Layer::of);
        if let Some(layer) = layer {
            let _ = tile_map.set_made((wx, wy, layer), made.clone());
        }
    };
    match action.plain() {
        SiteAction::Build(structure) => {
            let _ = apply_build(defs(world), tile_map, wx, wy, structure);
            keep(tile_map);
            let _ = crate::game::construction::face_built_tile(
                defs(world),
                tile_map,
                wx,
                wy,
                facing,
                turned,
            );
        }
        SiteAction::BuildMaterial(id) => {
            let _ = apply_material(defs(world), tile_map, wx, wy, id);
            keep(tile_map);
            let _ = crate::game::construction::face_built_tile(
                defs(world),
                tile_map,
                wx,
                wy,
                facing,
                turned,
            );
        }
        SiteAction::Repair(repair) => {
            let _ = repair.finish(tile_map, wx, wy);
        }
        SiteAction::RepairObject(_) => {
            crate::game::power::fault::mend_at(world, player_pos.with_xy(wx, wy));
        }
        // Done in `work`, with the whole grid at hand.
        SiteAction::BuildObject(_) | SiteAction::Refit(_) | SiteAction::Shaped(..) => {}
        SiteAction::Deconstruct => {
            let result = deconstruct(defs(world), tile_map, wx, wy, below);
            // Refund the cost: inventory first, overflow dropped on the
            // player's tile.
            refund_items(world, actor, player_pos, &result.refund);
        }
        SiteAction::Mount { .. } | SiteAction::Unmount { .. } => {
            let refund = crate::game::fixtures::finish(defs(world), tile_map, wx, wy, action, made);
            refund_items(world, actor, player_pos, &refund);
        }
        SiteAction::Lay(_) | SiteAction::TakeUp(_) => {
            let refund = crate::game::subfloor::finish(defs(world), tile_map, wx, wy, action, made);
            refund_items(world, actor, player_pos, &refund);
        }
    }

    if action.takes_shape(defs(world)) {
        let _ = tile_map.set_shape(wx, wy, action.shape());
    }

    // Fixtures that came down give their cost back.
    let refund = settle_changed_tile(world, tile_map, player_pos.with_xy(wx, wy));
    refund_items(world, actor, player_pos, &refund);

    // Remove the site entity.
    let mut site_entity = None;
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, pos, _site) in query.iter(world) {
        if *pos == player_pos.with_xy(wx, wy) {
            site_entity = Some(entity);
        }
    }
    if let Some(entity) = site_entity {
        world.entity_mut(entity).despawn();
    }
}

/// Finish deconstructing an object (a reactor) from its site at `site`,
/// one of its tiles: the object goes, its `cost` is refunded (inventory
/// first, overflow on the player's tile), and the site is removed. Its
/// power and light stop with it: those systems read the objects each tick.
fn remove_object(
    world: &mut World,
    actor: Entity,
    player_pos: Position,
    object: crate::game::objects::ObjectAt,
    site: Position,
) {
    let refund = crate::game::objects::paid_for(world, object);
    let fitted = parts::lift(world, object.entity);
    world.entity_mut(object.entity).despawn();
    refund_items(world, actor, player_pos, &refund);
    parts::give_back(world, actor, fitted.0);
    let mut site_entity = None;
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, pos, _) in query.iter(world) {
        if *pos == site {
            site_entity = Some(entity);
        }
    }
    if let Some(entity) = site_entity {
        world.entity_mut(entity).despawn();
    }
}

/// Give `cost` items to `actor`: the possessed get them into the hands and
/// worn storage (`stock::give`), anyone else into the hands only
/// (`stock::hand`), so they put it all to use or away. Anything that does
/// not fit is left on the ground at their tile, in stacks of at most each
/// item's `max_stack`.
fn refund_items(
    world: &mut World,
    actor: bevy_ecs::entity::Entity,
    player_pos: Position,
    cost: &[(Ware, u16)],
) {
    let possessed = world
        .get_resource::<crate::game::engine::PossessedActor>()
        .and_then(|p| p.0);
    for &(ware, count) in cost {
        match possessed == Some(actor) {
            true => stock::give_made(world, actor, player_pos, (ware.item, ware.variant), count),
            false => stock::hand(world, actor, player_pos, ware, count),
        }
    }
}

/// The game's definitions (the `Defs` resource).
fn defs(world: &World) -> &crate::game::defs::Defs {
    world.resource::<crate::game::defs::Defs>()
}

#[cfg(test)]
mod tests;
