//! Rocks and hulls of nobody's that have been taken apart to the last tile
//! are gone: nothing to fly round, to see or to land on.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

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
pub fn spent_system(world: &mut World) {
    with_grids(world, |world, grids| {
        let spent: Vec<GridId> = grids.iter().filter(|g| is_spent(g)).map(|g| g.id).collect();
        for id in spent {
            take_away(world, grids, id);
        }
    });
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
    grid.owner == GridOwner::Neutral && grid.levels.iter().all(|(_, l)| bare(&l.tile_map))
}

fn take_away(world: &mut World, grids: &mut Grids, id: GridId) {
    let on_it = read::with::<Position>(world).filter(|(_, at)| at.grid == id);
    let (mut people, mut things) = (Vec::new(), false);
    for (e, _) in on_it {
        match (e.contains::<Body>(), e.get::<PersistId>()) {
            (true, Some(&who)) => people.push((who.0, e.id())),
            _ => things = true,
        }
    }
    people.sort_unstable();
    let people: Vec<Entity> = people.into_iter().map(|(_, e)| e).collect();
    for who in people {
        launch(world, grids, who, (0, 0));
    }
    if !things {
        grids.remove(id);
    }
}
