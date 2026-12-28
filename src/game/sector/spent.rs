//! Rocks and hulls of nobody's that have been taken apart to the last tile
//! are gone: nothing to fly round, to see or to land on. One with something
//! still lying on it stays, for as long as that does, so what was found out
//! about it is kept ([`Bare`]) and not looked for again every tick.

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Local;
use bevy_ecs::world::{EntityRef, World};

use crate::game::grid::{Grid, GridId, GridOwner, Grids};
use crate::game::medical::Body;
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::spacewalk::push_off::launch;
use crate::game::world::{PersistId, Position, TileKind, TileMap};

/// Takes away nobody's grids that have no tile left, after everything that
/// changes tiles. Whoever still held on to one is adrift where they were.
/// While anything else lies there, or is planned, the grid stays to keep
/// it, though it is in nobody's way (`gap.rs`).
pub fn spent_system(world: &mut World, mut known: Local<BTreeMap<GridId, Bare>>) {
    with_grids(world, |world, grids| {
        let mut spent: BTreeMap<GridId, Bare> = BTreeMap::new();
        for grid in grids.iter().filter(|g| g.owner == GridOwner::Neutral) {
            let same = known.remove(&grid.id).filter(|b| b.tiles == tiles(grid));
            let bare = same.or_else(|| {
                is_spent(grid).then(|| Bare {
                    tiles: tiles(grid),
                    keeper: None,
                })
            });
            spent.extend(bare.map(|b| (grid.id, b)));
        }
        spent.retain(|&id, bare| {
            bare.keeper = take_away(world, grids, id, bare.keeper);
            bare.keeper.is_some()
        });
        *known = spent;
    });
}

/// A grid with no tile left, there only for what lies on it. Not saved.
#[derive(Debug)]
pub struct Bare {
    /// Its tiles, by each level's [`TileMap::generation`].
    tiles: Vec<u64>,
    /// Something that lies on it.
    keeper: Option<Entity>,
}

/// The state of the tiles of `grid`.
fn tiles(grid: &Grid) -> Vec<u64> {
    let levels = grid.levels.iter();
    levels.map(|(_, l)| l.tile_map.generation()).collect()
}

/// Whether nothing is left of `grid`. The first tile found answers it, so
/// this costs next to nothing for all that are still there.
fn is_spent(grid: &Grid) -> bool {
    let bare = |map: &TileMap| {
        let mut kinds = map.cells().0.iter();
        kinds.all(|k| matches!(k, TileKind::Space | TileKind::Open))
            && map.fixtures().is_empty()
            && (0..map.height()).all(|y| (0..map.width()).all(|x| !map.has_subfloor(x, y)))
    };
    grid.levels.iter().all(|(_, l)| bare(&l.tile_map))
}

/// Set everyone on grid `id` adrift, and take it away unless something else
/// is there. Returns what that is: `keeper`, what it was the last time, if
/// it still is.
fn take_away(
    world: &mut World,
    grids: &mut Grids,
    id: GridId,
    keeper: Option<Entity>,
) -> Option<Entity> {
    let is_person = |e: &EntityRef| e.contains::<Body>() && e.contains::<PersistId>();
    let is_on = |e: &EntityRef| e.get::<Position>().is_some_and(|at| at.grid == id);
    let still = |&e: &Entity| {
        let there = world.get_entity(e);
        there.is_some_and(|e| is_on(&e) && !is_person(&e))
    };
    let keeper = keeper.filter(still).or_else(|| {
        let mut all = read::with::<Position>(world);
        all.find(|(e, _)| is_on(e) && !is_person(e))
            .map(|(e, _)| e.id())
    });
    let mut people: Vec<(u64, Entity)> = read::with_both::<Body, PersistId>(world)
        .filter(|(e, ..)| is_on(e))
        .map(|(e, _, who)| (who.0, e.id()))
        .collect();
    people.sort_unstable();
    let people: Vec<Entity> = people.into_iter().map(|(_, e)| e).collect();
    for who in people {
        launch(world, grids, who, (0, 0));
    }
    if keeper.is_none() {
        grids.remove(id);
    }
    keeper
}
