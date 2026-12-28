//! The unclaimed stacks crew may fetch, and the nearest of them.
//!
//! A pass over the board asks for one kind of thing after another:
//! [`FreeStacks`] goes through the items once for all of them. A single
//! search ([`nearest_item`]) looks only at what it wants.

use std::cell::{OnceCell, RefCell};
use std::cmp::Reverse;
use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::{EntityRef, World};

use crate::game::blueprint::{set_aside, Claims};
use crate::game::crafting::Ware;
use crate::game::equipment::{Contents, StorageUnit};
use crate::game::fabricator::Pick;
use crate::game::fast_hash::{FastMap, FastSet};
use crate::game::grid::Grids;
use crate::game::left_alone::LeftAlone;
use crate::game::pathfinding::{
    find_nearest_across, find_nearest_out, walkable_from, MAX_SEARCH_NODES,
};
use crate::game::pawn_orders::{beside, can_stand};
use crate::game::reservations::ReservedFor;
use crate::game::world::{Item, PersistId, Position};
use crate::game::{read, storage, Defs};

/// A stack: where it is, or the container it is in, and its `PersistId`.
type Place = (Position, u64);

/// The stacks of one thing: how many of it there are, and where.
#[derive(Default)]
struct Found {
    count: u32,
    places: Vec<Place>,
}

/// Every unclaimed stack on the player's grids by kind, gone through when
/// one is first asked for. Good for as long as nothing in the world changes.
pub(super) struct FreeStacks<'a> {
    world: &'a World,
    grids: &'a Grids,
    by_kind: OnceCell<FastMap<u16, BTreeMap<Ware, Found>>>,
    /// What is set aside for building with.
    set_aside: OnceCell<BTreeMap<Ware, u32>>,
    claims: OnceCell<Claims>,
    /// Everywhere one can walk to from places nothing was found from.
    regions: RefCell<Vec<FastSet<Position>>>,
    /// What was asked for that there is none of within reach.
    lacking: RefCell<Vec<Pick>>,
}

impl<'a> FreeStacks<'a> {
    pub fn new(world: &'a World, grids: &'a Grids) -> Self {
        Self {
            world,
            grids,
            by_kind: OnceCell::new(),
            set_aside: OnceCell::new(),
            claims: OnceCell::new(),
            regions: RefCell::default(),
            lacking: RefCell::default(),
        }
    }

    /// The nearest stack of `kind` to bring to `to` ([`nearest_item`]), not
    /// of what is all set aside for building with.
    pub fn nearest(&self, kind: u16, to: Position) -> Option<Place> {
        self.nearest_of(Pick::Any(kind), to, false, false)
    }

    /// The nearest stack of what `pick` takes; with `out`, for someone in a
    /// suit, who goes through sealed airlocks and along the hull. Of any of a
    /// kind, not what is all set aside, unless it is `urgent`.
    pub fn nearest_of(&self, pick: Pick, to: Position, out: bool, urgent: bool) -> Option<Place> {
        let Some(all) = self.by_kind().get(&pick.item()) else {
            self.lacks(pick);
            return None;
        };
        let free = |(ware, found): &(&Ware, &Found)| match pick {
            Pick::This(only) => only == **ware,
            Pick::Any(_) => {
                urgent || found.count > self.set_aside().get(ware).copied().unwrap_or(0)
            }
        };
        let places = all.iter().filter(free).flat_map(|(_, f)| &f.places);
        let places: Vec<Place> = places.copied().collect();
        let found = match !out && self.cut_off(&places, to) {
            true => None,
            false => nearest_of(self.world, self.grids, &places, to, out),
        };
        if found.is_none() && !out && !places.is_empty() {
            self.look(to);
        }
        // What is all set aside is not lacking.
        if found.is_none()
            && all
                .keys()
                .all(|&ware| !pick.takes(ware) || !places.is_empty())
        {
            self.lacks(pick);
        }
        found
    }

    /// Whether surely nobody can bring any of `places` to `to`: it is
    /// somewhere looked round before that they are neither in nor beside.
    fn cut_off(&self, places: &[Place], to: Position) -> bool {
        let near = |region: &FastSet<Position>, at: Position| {
            region.contains(&at) || beside(at).any(|(p, _)| region.contains(&p))
        };
        let regions = self.regions.borrow();
        let mut around = regions.iter().filter(|r| r.contains(&to));
        around.any(|r| !places.iter().any(|&(at, _)| near(r, at)))
    }

    /// Work out where one can walk to from `to`, unless it was.
    fn look(&self, to: Position) {
        let known = |regions: &[FastSet<Position>]| regions.iter().any(|r| r.contains(&to));
        if !known(&self.regions.borrow()) {
            let region = walkable_from(self.grids, self.world.resource(), to);
            self.regions.borrow_mut().extend(region);
        }
    }

    /// What is claimed for each blueprint.
    pub fn claims(&self) -> &Claims {
        self.claims.get_or_init(|| Claims::of(self.world))
    }

    /// There is none of what `pick` takes within reach.
    pub fn lacks(&self, pick: Pick) {
        self.lacking.borrow_mut().push(pick);
    }

    /// Everything that was asked for and is not to be had.
    pub fn lacking(self) -> Vec<Pick> {
        self.lacking.into_inner()
    }

    fn by_kind(&self) -> &FastMap<u16, BTreeMap<Ware, Found>> {
        self.by_kind.get_or_init(|| {
            let mut by_kind: FastMap<u16, BTreeMap<Ware, Found>> = FastMap::default();
            each_free(
                self.world,
                self.grids,
                |_| true,
                |item, place| {
                    let kind = by_kind.entry(item.item_type_id).or_default();
                    let found = kind.entry(Ware::of(item)).or_default();
                    found.count += u32::from(item.stack_count);
                    found.places.push(place);
                },
            );
            by_kind
        })
    }

    fn set_aside(&self) -> &BTreeMap<Ware, u32> {
        self.set_aside
            .get_or_init(|| set_aside(self.world, self.claims()))
    }
}

/// The unclaimed item that is `wanted` to bring to `to` (where a hauler drops
/// it for a blueprint, or a reactor): lying loose, or in a container that
/// lies somewhere, on the player's grids only (never a derelict's, docked
/// or not: salvage is by order), and that crew can walk to from `to`
/// (across docks; not in a storage unit nobody can stand before; picked up
/// from its tile, or from beside it where nobody can stand, as
/// [`crate::game::pawn_orders::path_to`] goes). The nearest by steps, found
/// by one search out from `to`; the lowest `PersistId` of those on the first
/// tile reached. `(where it is, its PersistId)`; `None` when none is within
/// reach.
pub(super) fn nearest_item(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(Entity) -> bool,
    to: Position,
) -> Option<Place> {
    let mut found = Vec::new();
    each_free(world, grids, wanted, |_, place| found.push(place));
    nearest_of(world, grids, &found, to, false)
}

/// The unclaimed item to bring to `to` that `rank`s highest, the nearest of
/// those as good ([`nearest_item`]); `rank` gives `None` for one that will
/// not do. With `out`, for someone in a suit.
pub(super) fn best_item(
    world: &World,
    grids: &Grids,
    rank: impl Fn(&Item) -> Option<i64>,
    to: Position,
    out: bool,
) -> Option<Place> {
    let mut found: BTreeMap<Reverse<i64>, Vec<Place>> = BTreeMap::new();
    each_free(
        world,
        grids,
        |_| true,
        |item, place| {
            if let Some(rank) = rank(item) {
                found.entry(Reverse(rank)).or_default().push(place);
            }
        },
    );
    let mut best_first = found.values();
    best_first.find_map(|as_good| nearest_of(world, grids, as_good, to, out))
}

/// [`nearest_item`], of any kind that is `wanted`.
pub(super) fn nearest_stack(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(u16) -> bool,
    to: Position,
) -> Option<Place> {
    let kind = |e: Entity| world.get::<Item>(e).map(|i| i.item_type_id);
    nearest_item(world, grids, |e| kind(e).is_some_and(&wanted), to)
}

/// `found` every unclaimed item that is `wanted` and lies on the player's
/// grids, or is in a container that does and can be got at. In no fixed
/// order.
fn each_free(
    world: &World,
    grids: &Grids,
    wanted: impl Fn(Entity) -> bool,
    mut found: impl FnMut(&Item, Place),
) {
    let players = |at: Position| grids.get(at.grid).is_some_and(|g| g.owner.is_player());
    let free = |e: &EntityRef| {
        !e.contains::<ReservedFor>() && !e.contains::<LeftAlone>() && wanted(e.id())
    };
    for (entity, item, &at) in read::with_both::<Item, Position>(world) {
        if players(at) && free(&entity) {
            if let Some(id) = entity.get::<PersistId>() {
                found(item, (at, id.0));
            }
        }
    }
    for (holder, contents, &at) in read::with_both::<Contents, Position>(world) {
        if !players(at) {
            continue;
        }
        let inside = contents.0.iter().filter_map(|&e| world.get_entity(e));
        let mut inside = inside
            .filter(|e| !e.contains::<Position>() && free(e))
            .peekable();
        // Asked only of those with something in them: it takes longer.
        if inside.peek().is_none()
            || (holder.contains::<StorageUnit>()
                && !storage::can_be_used(world, grids, holder.id()))
        {
            continue;
        }
        for entity in inside {
            if let (Some(item), Some(id)) = (entity.get::<Item>(), entity.get::<PersistId>()) {
                found(item, (at, id.0));
            }
        }
    }
}

/// The nearest of `found` to `to` ([`nearest_item`]), going `out` into space
/// for someone in a suit.
fn nearest_of(
    world: &World,
    grids: &Grids,
    found: &[Place],
    to: Position,
    out: bool,
) -> Option<Place> {
    if found.is_empty() {
        return None;
    }
    // Each tile's lowest-id stack: looked up, never iterated.
    let mut stacks: FastMap<Position, u64> = FastMap::default();
    for &(at, id) in found {
        let lowest = stacks.entry(at).or_insert(id);
        *lowest = id.min(*lowest);
    }
    let defs = world.resource::<Defs>();
    let mut nearest = None;
    let reached = |p: Position| {
        let beside_it = beside(p)
            .filter_map(|(q, _)| Some((q, *stacks.get(&q)?)))
            .filter(|&(q, _)| !can_stand(defs, grids, q))
            .min_by_key(|&(_, id)| id);
        nearest = stacks.get(&p).map(|&id| (p, id)).or(beside_it);
        nearest.is_some()
    };
    match out {
        true => find_nearest_out(grids, defs, to, MAX_SEARCH_NODES, reached)?,
        false => find_nearest_across(grids, defs, to, MAX_SEARCH_NODES, reached)?,
    };
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    /// [`nearest_item`] as it is without going through containers first:
    /// each item's place looked for by itself.
    fn slowly(world: &World, grids: &Grids, kind: u16, to: Position) -> Option<Place> {
        let holder = |item: Entity| {
            read::with::<Contents>(world)
                .filter(|(e, c)| c.0.contains(&item) && e.contains::<Position>())
                .find(|(e, _)| {
                    !e.contains::<StorageUnit>() || storage::can_be_used(world, grids, e.id())
                })
                .and_then(|(e, _)| e.get::<Position>().copied())
        };
        let found: Vec<Place> = read::with::<Item>(world)
            .filter(|(e, i)| {
                i.item_type_id == kind && !e.contains::<ReservedFor>() && !e.contains::<LeftAlone>()
            })
            .filter_map(|(e, _)| {
                let at = e.get::<Position>().copied().or_else(|| holder(e.id()))?;
                Some((at, e.get::<PersistId>()?.0))
            })
            .filter(|(at, _)| grids.get(at.grid).is_some_and(|g| g.owner.is_player()))
            .collect();
        nearest_of(world, grids, &found, to, false)
    }

    #[test]
    fn every_kind_is_found_where_it_is_one_by_one() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..30 {
            engine.tick();
        }
        let to = engine.player_position().unwrap();
        // One of them claimed, and one left alone.
        let mut some = read::with::<Item>(&engine.ecs).map(|(e, _)| e.id());
        let (claimed, left) = (some.next().unwrap(), some.nth(5).unwrap());
        drop(some);
        engine.ecs.entity_mut(claimed).insert(ReservedFor {
            owner: 1,
            hauler: None,
        });
        engine.ecs.entity_mut(left).insert(LeftAlone);
        let (world, grids) = (&engine.ecs, engine.grids());
        let all = FreeStacks::new(world, grids);
        let mut there = 0;
        for item in &engine.defs().items {
            let kind = item.id;
            let slow = slowly(world, grids, kind, to);
            assert_eq!(all.nearest(kind, to), slow, "{}", item.name);
            assert_eq!(nearest_stack(world, grids, |k| k == kind, to), slow);
            there += usize::from(slow.is_some());
        }
        assert!(there > 10, "{there}");
    }
}
