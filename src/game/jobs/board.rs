//! The job board: what needs doing on the player's grids, worked out afresh
//! each tick from the world (reactors' fuel, blueprints, claimed stacks,
//! sites, who is on what), never kept. Jobs come reactors running low
//! first, then machines short of what they are stocked with, then blueprints, then sites, each in `PersistId` order, then
//! refineries, then fabricators, with nothing or nobody at them. Tidying
//! loose items onto stockpiles comes after all of them, for whoever is
//! left free ([`super::tidy`]).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::outside::way_in::{gets_in, shuts_out};
use super::{by_id, JobAssignment, JobKind, Load};
use crate::game::blueprint::{blocks, try_promote_blueprint, unclaimed_missing, Blueprint};
use crate::game::construction::ConstructionSite;
use crate::game::defs::FuelDef;
use crate::game::equipment::{Contents, StorageUnit};
use crate::game::fabricator;
use crate::game::fast_hash::FastMap;
use crate::game::grid::Grids;
use crate::game::left_alone::LeftAlone;
use crate::game::medical::hazard::{safe_in_suit, safe_unsuited};
use crate::game::pathfinding::{find_nearest_across, find_nearest_out, MAX_SEARCH_NODES};
use crate::game::pawn_orders::{beside, can_stand, stands, PawnOrder};
use crate::game::power::fuel::fuel_of;
use crate::game::refining;
use crate::game::reservations::ReservedFor;
use crate::game::schedule::TickCount;
use crate::game::spacewalk::can_stay;
use crate::game::storage;
use crate::game::workplace::has_site;
use crate::game::world::{Decoration, Item, PersistId, Position, WorkingOn};
use crate::game::{read, Defs};

/// Turn every blueprint on the player's grids that has all it needs into a
/// site, in `PersistId` order.
pub fn promote_ready(world: &mut World, grids: &Grids) {
    for (_, bp, _) in blueprints(world, grids) {
        try_promote_blueprint(world, grids, bp);
    }
}

/// Ticks between two looks for supplies nobody is waiting for: fuel for a
/// reactor running low, ore for an idle refinery, materials for a fabricator. Each look goes through
/// every item there is, most often for nothing.
pub const SUPPLY_LOOK_TICKS: u64 = 5;

/// The jobs nobody has taken, in the order they are handed out.
pub fn open_jobs(world: &World, grids: &Grids) -> Vec<JobKind> {
    let taken: Vec<JobKind> = read::with::<JobAssignment>(world)
        .map(|(_, a)| a.job)
        .collect();
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let looks = tick.is_multiple_of(SUPPLY_LOOK_TICKS);
    let mut jobs = match looks {
        true => {
            let mut jobs = refuel_jobs(world, grids, &taken);
            jobs.extend(stock_jobs(world, grids, &taken));
            jobs.extend(farm_jobs(world, grids, &taken));
            jobs
        }
        false => Vec::new(),
    };
    for (bp_id, bp, at) in blueprints(world, grids) {
        if let Some(target) = drop_target(world, grids, bp, at) {
            jobs.extend(hauls(world, grids, &taken, (bp_id, bp), target, false));
        }
    }
    let sites = open_sites(world, grids, &taken);
    jobs.extend(sites.into_iter().filter(|j| !needs_suit(world, grids, j)));
    jobs.extend(refine_jobs(world, grids, &taken, looks));
    jobs.extend(fabricate_jobs(world, grids, &taken, looks));
    jobs
}

/// What is still to be brought to `target` for the blueprint `bp` that
/// nobody brings and there is some of; `out` when someone in a suit is to
/// bring it.
fn hauls(
    world: &World,
    grids: &Grids,
    taken: &[JobKind],
    (blueprint, bp): (u64, Entity),
    target: Position,
    out: bool,
) -> Vec<JobKind> {
    let kind = |e: Entity| world.get::<Item>(e).map(|i| i.item_type_id);
    let haul = |(item_type, count): (u16, u16)| {
        let hauled = taken.iter().any(|job| {
            matches!(*job, JobKind::HaulToBlueprint { blueprint: b, item_type: t, .. }
                if (b, t) == (blueprint, item_type))
        });
        if hauled {
            return None;
        }
        let (source, source_item) =
            nearest_for(world, grids, |e| kind(e) == Some(item_type), target, out)?;
        Some(JobKind::HaulToBlueprint {
            blueprint,
            item_type,
            count,
            source,
            source_item,
            target,
        })
    };
    let missing = unclaimed_missing(world, bp).into_iter();
    missing.filter_map(haul).collect()
}

/// The jobs nobody has taken that take a space suit ([`super::outside`]):
/// sites, then what blueprints lack.
pub(super) fn suit_jobs(world: &World, grids: &Grids) -> Vec<JobKind> {
    let taken: Vec<JobKind> = read::with::<JobAssignment>(world)
        .map(|(_, a)| a.job)
        .collect();
    let mut jobs = open_sites(world, grids, &taken);
    jobs.retain(|job| needs_suit(world, grids, job));
    for (id, bp, at) in blueprints(world, grids) {
        if let Some(target) = outside_target(world, grids, bp, at) {
            jobs.extend(hauls(world, grids, &taken, (id, bp), target, true));
        }
    }
    jobs
}

/// Whether a site can be worked on only by someone in a suit: nowhere to do
/// it from has air fit for anyone else.
fn needs_suit(world: &World, grids: &Grids, job: &JobKind) -> bool {
    let JobKind::WorkSite { site, at } = *job else {
        return false;
    };
    let site = by_id(world, site).and_then(|e| world.get::<ConstructionSite>(e));
    let Some(action) = site.map(|s| s.action) else {
        return false;
    };
    let from = stands(world, grids, &PawnOrder::Build { action, at });
    suited_only(world.resource(), grids, from.into_iter().map(|(p, _)| p))
        .next()
        .is_some()
}

/// Those of `places` where someone in a suit could stand and be safe; none
/// when there is one among them for everybody.
fn suited_only<'a>(
    defs: &'a Defs,
    grids: &'a Grids,
    places: impl Iterator<Item = Position>,
) -> impl Iterator<Item = Position> + 'a {
    let stand = |p: &Position| can_stand(defs, grids, *p) || can_stay(grids, defs, *p);
    let mut places: Vec<Position> = places.filter(stand).collect();
    if places
        .iter()
        .any(|&p| can_stand(defs, grids, p) && safe_unsuited(defs, grids, p))
    {
        places.clear();
    }
    places.into_iter().filter(|&p| safe_in_suit(defs, grids, p))
}

/// [`drop_target`] for someone in a suit, where nobody else could bring
/// things: out in space rather than in what is being closed off, unless it
/// is the only way in from there.
fn outside_target(world: &World, grids: &Grids, bp: Entity, at: Position) -> Option<Position> {
    let defs = world.resource::<Defs>();
    let blocking = world
        .get::<Blueprint>(bp)
        .is_some_and(|b| blocks(defs, b.action));
    let on_it = (!blocking).then_some(at).into_iter();
    let places = on_it.chain(beside(at).map(|(p, _)| p));
    let free = places.filter(|&p| storage::unit_at(world, p).is_none());
    let fit: Vec<Position> = suited_only(defs, grids, free).collect();
    let gets_in = |p: Position| gets_in(defs, grids, p, Some(at));
    let out = |&&p: &&Position| blocking && can_stay(grids, defs, p) && gets_in(p);
    let back = |&&p: &&Position| blocking && gets_in(p);
    let place = fit.iter().find(out).or_else(|| fit.iter().find(back));
    place.or(fit.first()).copied()
}

/// How many reactors are refuelled at a time while none is nearly out: those
/// that started together run low together, and would take every hand at once.
const CALM_REFUELS: usize = 2;

/// Fuel for the reactors on the player's grids running low that nobody is
/// bringing fuel to: as many whole items as each has room for. The nearly
/// out (below `warn_below`) all get some; of the others, those with the
/// least left first, [`CALM_REFUELS`] at a time.
fn refuel_jobs(world: &World, grids: &Grids, taken: &[JobKind]) -> Vec<JobKind> {
    let is_refuel = |job: &&JobKind| matches!(job, JobKind::RefuelReactor { .. });
    let mut under_way = taken.iter().filter(is_refuel).count();
    let mut low: Vec<(u32, u64, FuelDef, Position)> = read::with::<Decoration>(world)
        .filter_map(|(e, _)| {
            let (id, at) = (e.get::<PersistId>()?.0, *e.get::<Position>()?);
            let (left, def) = fuel_of(world, e.id())?;
            (left < def.refuel_below && is_players(grids, at)).then_some((left, id, def, at))
        })
        .collect();
    low.sort_unstable_by_key(|&(left, id, ..)| (left, id));
    let mut jobs = Vec::new();
    for (left, id, def, at) in low {
        if left >= def.warn_below && under_way >= CALM_REFUELS {
            continue;
        }
        let room = u16::try_from(def.capacity.saturating_sub(left) / def.per_item).unwrap_or(0);
        let fuelling = taken
            .iter()
            .any(|job| matches!(*job, JobKind::RefuelReactor { reactor: r, .. } if r == id));
        if room == 0 || fuelling {
            continue;
        }
        let Some((source, source_item)) = source(world, grids, def.item, at) else {
            continue;
        };
        under_way += 1;
        jobs.push(JobKind::RefuelReactor {
            reactor: id,
            at,
            source,
            source_item,
            count: room,
        });
    }
    jobs
}

/// What the machines kept stocked are short of, where nobody brings them
/// any and there is some.
fn stock_jobs(world: &World, grids: &Grids, taken: &[JobKind]) -> Vec<JobKind> {
    let brought =
        |to: Position| move |job: &JobKind| matches!(*job, JobKind::Stock { at, .. } if at == to);
    let short = crate::game::stocking::short(world.resource::<Defs>(), grids);
    let open = short
        .into_iter()
        .filter(|&(at, ..)| !taken.iter().any(brought(at)) && !has_site(world, at));
    open.filter_map(|(at, kind, count)| {
        let (source, item) = source(world, grids, kind, at)?;
        let load = Load {
            source,
            item,
            count,
        };
        Some(JobKind::Stock { at, load })
    })
    .collect()
}

/// The player's trays with something to do at them, that nobody is at or
/// has the job for.
fn farm_jobs(world: &World, grids: &Grids, taken: &[JobKind]) -> Vec<JobKind> {
    let ready = crate::game::farming::ready_trays(world.resource::<Defs>(), grids);
    if ready.is_empty() {
        return Vec::new();
    }
    let worked: Vec<Position> = read::with::<WorkingOn>(world).map(|(_, w)| w.0).collect();
    let open = ready
        .into_iter()
        .filter(|at| !worked.contains(at) && !has_site(world, *at))
        .map(|tray| JobKind::Farm { tray });
    open.filter(|job| !taken.contains(job)).collect()
}

/// Refineries on the player's grids that run and nobody is at or has the
/// job for, by grid, level and tile: one with ore in it to work off, an
/// empty one to load with the first ore there is, as `refining.ron` lists
/// them (only on a tick that `looks` for some).
fn refine_jobs(world: &World, grids: &Grids, taken: &[JobKind], looks: bool) -> Vec<JobKind> {
    let mut idle: Vec<Position> = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        for (z, level) in grid.levels.iter() {
            let powered = level.power.powered.iter();
            let running = powered.filter(|&&at| refining::runs(level, at));
            idle.extend(running.map(|&(x, y)| Position::new(grid.id, x, y, z)));
        }
    }
    if idle.is_empty() {
        return Vec::new();
    }
    let worked: Vec<Position> = read::with::<WorkingOn>(world).map(|(_, w)| w.0).collect();
    let has_job = |at: Position| {
        let its =
            |job: &JobKind| matches!(*job, JobKind::RefineOre { refinery, .. } if refinery == at);
        taken.iter().any(its)
    };
    idle.retain(|&at| !worked.contains(&at) && !has_job(at) && !has_site(world, at));
    idle.sort_unstable_by_key(|at| (at.grid, at.z, at.y, at.x));
    let def = &world.resource::<Defs>().refining;
    // Which ores there are at all: most of the time none, and no search.
    let items = looks.then(|| read::with::<Item>(world).map(|(_, item)| item.item_type_id));
    let ores = items.into_iter().flatten();
    let kinds: Vec<u16> = ores.filter(|&kind| def.recipe(kind).is_some()).collect();
    let job = |refinery: Position| {
        if refining::is_ready(grids, refinery) {
            let load = None;
            return Some(JobKind::RefineOre { refinery, load });
        }
        let mut there = def.recipes.iter().filter(|r| kinds.contains(&r.input.0));
        there.find_map(|recipe| {
            let (source, item) = source(world, grids, recipe.input.0, refinery)?;
            let count = def.takes(recipe, def.load);
            let load = Load {
                source,
                item,
                count,
            };
            Some(JobKind::RefineOre {
                refinery,
                load: Some(load),
            })
        })
    };
    idle.into_iter().filter_map(job).collect()
}

/// Fabricators on the player's grids that have power and something to make,
/// and nobody at them or with the job for them, by grid, level and tile:
/// the next thing one lacks (only on a tick that `looks` for some), or the
/// work once it has all.
fn fabricate_jobs(world: &World, grids: &Grids, taken: &[JobKind], looks: bool) -> Vec<JobKind> {
    let defs = world.resource::<Defs>();
    let mut open: Vec<Position> = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        for (z, level) in grid.levels.iter() {
            let tiles = level.fabricators.keys();
            open.extend(tiles.map(|&(x, y)| Position::new(grid.id, x, y, z)));
        }
    }
    open.retain(|&at| fabricator::at_work(grids, defs, at).is_some());
    if open.is_empty() {
        return Vec::new();
    }
    let worked: Vec<Position> = read::with::<WorkingOn>(world).map(|(_, w)| w.0).collect();
    let has_job = |at: Position| {
        let mut jobs = taken.iter();
        jobs.any(|job| matches!(*job, JobKind::Fabricate { fabricator, .. } if fabricator == at))
    };
    let job = |at: Position| {
        let (its, recipe) = fabricator::at_work(grids, defs, at)?;
        let load = match its.missing(recipe) {
            None => None,
            Some(_) if !looks => return None,
            Some((kind, count)) => {
                let (source, item) = source(world, grids, kind, at)?;
                Some(Load {
                    source,
                    item,
                    count,
                })
            }
        };
        Some(JobKind::Fabricate {
            fabricator: at,
            load,
        })
    };
    open.into_iter()
        .filter(|&at| !worked.contains(&at) && !has_job(at) && !has_site(world, at))
        .filter_map(job)
        .collect()
}

/// The sensor consoles of the player's with something to do at them, and
/// nobody at them or with the job for them; on a tick that looks for
/// supplies only.
pub(super) fn sensor_jobs(world: &World, grids: &Grids) -> Vec<JobKind> {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !tick.is_multiple_of(SUPPLY_LOOK_TICKS) {
        return Vec::new();
    }
    let worked: Vec<Position> = read::with::<WorkingOn>(world).map(|(_, w)| w.0).collect();
    let taken: Vec<JobKind> = read::with::<JobAssignment>(world)
        .map(|(_, a)| a.job)
        .collect();
    crate::game::sensors::ready_consoles(world, grids)
        .into_iter()
        .filter(|at| !worked.contains(at) && !has_site(world, *at))
        .map(|console| JobKind::ManSensors { console })
        .filter(|job| !taken.contains(job))
        .collect()
}

/// The blueprints on the player's grids there is something to join to
/// ([`can_join`]): `(PersistId, entity, where)`.
pub(super) fn blueprints(world: &World, grids: &Grids) -> Vec<(u64, Entity, Position)> {
    let mut found: Vec<_> = read::with::<Blueprint>(world)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
        .filter(|&(_, _, at)| is_players(grids, at))
        .collect();
    found.sort_unstable_by_key(|&(id, ..)| id);
    found
}

/// Sites on the player's grids that nobody works on or has the job for, and
/// that shut nobody out.
fn open_sites(world: &World, grids: &Grids, taken: &[JobKind]) -> Vec<JobKind> {
    let worked: Vec<Position> = read::with::<WorkingOn>(world).map(|(_, w)| w.0).collect();
    let mut sites: Vec<(u64, Position)> = read::with::<ConstructionSite>(world)
        .filter_map(|(e, site)| {
            let at = *e.get::<Position>()?;
            Some((e.get::<PersistId>()?.0, at, site.action))
        })
        .filter(|&(id, at, action)| {
            is_players(grids, at)
                && can_join(world, grids, at)
                && !worked.contains(&at)
                && !taken.contains(&JobKind::WorkSite { site: id, at })
                && !shuts_out(world, grids, action, at)
        })
        .map(|(id, at, _)| (id, at))
        .collect();
    sites.sort_unstable_by_key(|&(id, _)| id);
    sites
        .into_iter()
        .map(|(site, at)| JobKind::WorkSite { site, at })
        .collect()
}

/// Whether what is built at `at` holds on to something. What is planned
/// further out waits for what is between, so a floor grows from its edge.
fn can_join(world: &World, grids: &Grids, at: Position) -> bool {
    let grid = grids.get(at.grid);
    grid.is_some_and(|g| crate::game::collapse::pieces::is_joined(g, world.resource(), at))
}

fn is_players(grids: &Grids, at: Position) -> bool {
    grids.get(at.grid).is_some_and(|g| g.owner.is_player())
}

/// Where a hauler puts things down for the blueprint `bp` at `at`: on its
/// tile, or beside it when what it builds would block the tile (so the
/// hauler does not stand where it is to go up), nobody can stand there (a
/// wall to take down) or a storage unit would take them in. `None` with
/// nowhere to put them, or only where it takes a suit ([`suit_jobs`]).
pub(super) fn drop_target(
    world: &World,
    grids: &Grids,
    bp: Entity,
    at: Position,
) -> Option<Position> {
    let defs = world.resource::<Defs>();
    let blocking = world
        .get::<Blueprint>(bp)
        .is_some_and(|b| blocks(defs, b.action));
    let fits = |p: Position| can_stand(defs, grids, p) && storage::unit_at(world, p).is_none();
    let on_it = (!blocking).then_some(at).into_iter();
    let places = on_it.chain(beside(at).map(|(p, _)| p));
    places
        .filter(|&p| fits(p))
        .find(|&p| safe_unsuited(defs, grids, p) || !safe_in_suit(defs, grids, p))
}

/// The unclaimed stack of `kind` to bring to `to` (where a hauler drops it
/// for a blueprint, or a reactor): lying loose, or in a container that
/// lies somewhere, on the player's grids only (never a derelict's, docked
/// or not: salvage is by order), and that crew can walk to from `to`
/// (across docks; not in a storage unit nobody can stand before; picked up from its tile, or from beside it where nobody
/// can stand, as [`crate::game::pawn_orders::path_to`] goes). The nearest
/// by steps, found by one search out from `to`; the lowest `PersistId` of
/// those on the first tile reached. `(where it is, its PersistId)`; `None`
/// when no stack is within reach, so the job is not on the board at all.
fn source(world: &World, grids: &Grids, kind: u16, to: Position) -> Option<(Position, u64)> {
    nearest_stack(world, grids, |k| k == kind, to)
}

/// [`source`], of any kind that is `wanted`.
pub(super) fn nearest_stack(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(u16) -> bool,
    to: Position,
) -> Option<(Position, u64)> {
    let kind = |e: Entity| world.get::<Item>(e).map(|i| i.item_type_id);
    nearest_item(world, grids, |e| kind(e).is_some_and(&wanted), to)
}

/// [`source`], of any item that is `wanted`.
pub(super) fn nearest_item(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(Entity) -> bool,
    to: Position,
) -> Option<(Position, u64)> {
    nearest_for(world, grids, wanted, to, false)
}

/// [`nearest_item`]; with `out`, for someone in a suit, who goes through
/// sealed airlocks and along the hull.
fn nearest_for(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(Entity) -> bool,
    to: Position,
    out: bool,
) -> Option<(Position, u64)> {
    let holders: Vec<(Entity, Position)> = read::with::<Contents>(world)
        .filter_map(|(e, _)| Some((e.id(), *e.get::<Position>()?)))
        .filter(|&(e, _)| {
            world.get::<StorageUnit>(e).is_none() || storage::can_be_used(world, grids, e)
        })
        .collect();
    let contents = |container: Entity| world.get::<Contents>(container);
    let place = |item: Entity| {
        world.get::<Position>(item).copied().or_else(|| {
            holders
                .iter()
                .find(|&&(c, _)| contents(c).is_some_and(|c| c.0.contains(&item)))
                .map(|&(_, p)| p)
        })
    };
    // Each tile's lowest-id stack: looked up, never iterated.
    let mut stacks: FastMap<Position, u64> = FastMap::default();
    let found = read::with::<Item>(world)
        .filter(|(e, _)| !e.contains::<ReservedFor>() && !e.contains::<LeftAlone>())
        .filter(|(e, _)| wanted(e.id()))
        .filter_map(|(e, _)| Some((place(e.id())?, e.get::<PersistId>()?.0)));
    for (p, id) in found.filter(|&(p, _)| is_players(grids, p)) {
        stacks
            .entry(p)
            .and_modify(|b| *b = (*b).min(id))
            .or_insert(id);
    }
    if stacks.is_empty() {
        return None;
    }
    let defs = world.resource::<Defs>();
    let mut nearest = None;
    let found = |p: Position| {
        let beside_it = beside(p)
            .filter_map(|(q, _)| Some((q, *stacks.get(&q)?)))
            .filter(|&(q, _)| !can_stand(defs, grids, q))
            .min_by_key(|&(_, id)| id);
        nearest = stacks.get(&p).map(|&id| (p, id)).or(beside_it);
        nearest.is_some()
    };
    match out {
        true => find_nearest_out(grids, defs, to, MAX_SEARCH_NODES, found)?,
        false => find_nearest_across(grids, defs, to, MAX_SEARCH_NODES, found)?,
    };
    nearest
}
