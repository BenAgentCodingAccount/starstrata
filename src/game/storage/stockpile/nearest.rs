//! The nearest of some stockpile tiles from where a thing lies
//! ([`nearest`]), and what is remembered of it from tick to tick
//! ([`KnownPiles`]).
//!
//! The same loose stacks are looked at tick after tick, and the way to the
//! stockpiles from each is nearly always as it was. So for each place, the
//! stockpile tiles a search from it came to are kept in the order it came to
//! them: the nearest of any tiles is the first of those. That holds until
//! what the search walked over changes: something built or taken down
//! anywhere forgets it all, a door opening or shutting only the searches
//! that came by it.

use bevy_ecs::system::Resource;

use super::{order, StockpileFilter};
use crate::game::airlock::crew_would_open;
use crate::game::dock::DockLink;
use crate::game::fast_hash::{FastMap, FastSet};
use crate::game::grid::{GridId, Grids};
use crate::game::pathfinding::{find_nearest_across, MAX_SEARCH_NODES};
use crate::game::pawn_orders::{beside, can_stand};
use crate::game::world::{Position, TileKind, TileState};
use crate::game::Defs;

/// How many places are remembered at most: more, and it starts afresh.
const MOST_KEPT: usize = 4096;

/// Of `tiles`, the nearest to `from` by steps: a tile someone can stand on
/// when they reach it, one they can't (a storage unit) from beside it.
pub(super) fn nearest(
    defs: &Defs,
    grids: &Grids,
    from: Position,
    tiles: &[Position],
) -> Option<Position> {
    let wanted: FastSet<Position> = tiles.iter().copied().collect();
    let (reached, found) = search(defs, grids, from, tiles, &wanted, |_| {});
    reached.last().copied().filter(|_| found)
}

/// Those of `all` a search from `from` comes to, in order, up to the first
/// that is `wanted`; and whether it came to one. `looked_at` is told of
/// every place it takes a step from.
fn search(
    defs: &Defs,
    grids: &Grids,
    from: Position,
    all: &[Position],
    wanted: &FastSet<Position>,
    mut looked_at: impl FnMut(Position),
) -> (Vec<Position>, bool) {
    let goals: FastSet<Position> = all.iter().copied().collect();
    let from_beside = |q: &Position| !can_stand(defs, grids, *q);
    let from_beside: FastSet<Position> = all.iter().copied().filter(from_beside).collect();
    // Where one is come to: most places are not worth more than this one
    // look.
    let ends: FastSet<Position> = from_beside
        .iter()
        .flat_map(|&q| beside(q).map(|(p, _)| p))
        .chain(all.iter().copied())
        .collect();
    let mut reached = Vec::new();
    let found = find_nearest_across(grids, defs, from, MAX_SEARCH_NODES, |p| {
        looked_at(p);
        if !ends.contains(&p) {
            return false;
        }
        let first = reached.len();
        reached.extend(goals.contains(&p).then_some(p));
        let there = reached.len();
        reached.extend(
            beside(p)
                .map(|(q, _)| q)
                .filter(|q| from_beside.contains(q)),
        );
        reached[there..].sort_unstable_by_key(|&q| order(q));
        let hit = reached[first..].iter().position(|q| wanted.contains(q));
        if let Some(hit) = hit {
            reached.truncate(first + hit + 1);
        }
        hit.is_some()
    });
    (reached, found.is_some())
}

/// What the searches remembered depend on, but for doors and airlocks.
#[derive(Debug, Default, PartialEq)]
struct Ground {
    /// Each level's tiles and what objects block on it, by their
    /// generations.
    levels: Vec<(GridId, i16, u64, u64)>,
    links: Vec<DockLink>,
    zones: Vec<(Position, StockpileFilter)>,
}

impl Ground {
    fn now(grids: &Grids, zones: impl Iterator<Item = (Position, StockpileFilter)>) -> Self {
        let levels = grids.iter().flat_map(|g| {
            g.levels.iter().map(|(z, l)| {
                let (tiles, objects) = (l.tile_map.built_generation(), l.objects_generation());
                (g.id, z, tiles, objects)
            })
        });
        Self {
            levels: levels.collect(),
            links: grids.docks.links().to_vec(),
            zones: zones.collect(),
        }
    }
}

/// How a door or an airlock stands in the way: its state, and whether crew
/// would open it if it is sealed (which the air beside it decides).
type Shut = (Option<TileState>, bool);

fn shut(defs: &Defs, grids: &Grids, door: Position) -> Shut {
    let level = grids.get(door.grid).and_then(|g| g.level(door.z));
    let state = level.and_then(|l| l.tile_map.state(door.x, door.y));
    let sealed = matches!(state, Some(TileState::Airlock { sealed: true }));
    (state, sealed && crew_would_open(grids, defs, door))
}

/// What a search from one place found.
#[derive(Debug)]
struct Reached {
    /// The tiles that take the kind of thing, in the order they were come to.
    tiles: Vec<Position>,
    /// There are no others to come to.
    all: bool,
    /// The doors it came by, as they were.
    doors: Vec<(Position, Shut)>,
}

/// The searches remembered. Only ever what a new search would find, so it is
/// not saved and nothing depends on it but speed.
#[derive(Resource, Debug, Default)]
pub struct KnownPiles {
    ground: Ground,
    /// The doors and airlocks a step from each place may lead into.
    doors: FastMap<Position, Vec<Position>>,
    /// By where the thing lies and its kind.
    known: FastMap<(Position, u16), Reached>,
}

impl KnownPiles {
    /// Forget what no longer holds, with the stockpiles as they are now.
    /// Before the first [`Self::nearest`] after anything may have changed.
    pub(super) fn refresh(
        &mut self,
        grids: &Grids,
        zones: impl Iterator<Item = (Position, StockpileFilter)>,
    ) {
        let ground = Ground::now(grids, zones);
        if self.ground != ground {
            self.ground = ground;
            self.known.clear();
            self.doors = doors(grids);
        } else if self.known.len() > MOST_KEPT {
            self.known.clear();
        }
    }

    /// [`nearest`] of `tiles`, which are among `all` those that take things
    /// of `kind`. `from` is a place inside.
    pub(super) fn nearest(
        &mut self,
        defs: &Defs,
        grids: &Grids,
        (from, kind): (Position, u16),
        tiles: &[Position],
        all: impl FnOnce() -> Vec<Position>,
    ) -> Option<Position> {
        let wanted: FastSet<Position> = tiles.iter().copied().collect();
        if let Some(known) = self.known.get(&(from, kind)) {
            let holds = |&(door, was): &(Position, Shut)| shut(defs, grids, door) == was;
            let first = known.tiles.iter().find(|t| wanted.contains(t));
            if (first.is_some() || known.all) && known.doors.iter().all(holds) {
                return first.copied();
            }
        }
        let mut by: FastSet<Position> = FastSet::default();
        let mut doors = Vec::new();
        let (reached, found) = search(defs, grids, from, &all(), &wanted, |p| {
            for &door in self.doors.get(&p).into_iter().flatten() {
                if by.insert(door) {
                    doors.push((door, shut(defs, grids, door)));
                }
            }
        });
        let first = reached.last().copied().filter(|_| found);
        let reached = Reached {
            tiles: reached,
            all: !found,
            doors,
        };
        self.known.insert((from, kind), reached);
        first
    }
}

/// The doors and airlocks beside each place, and the port across from each
/// docked one.
fn doors(grids: &Grids) -> FastMap<Position, Vec<Position>> {
    let mut doors: FastMap<Position, Vec<Position>> = FastMap::default();
    for grid in grids.iter() {
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            let (tiles, width) = (map.cells().0, usize::from(map.width()));
            for (i, kind) in tiles.iter().enumerate() {
                if !matches!(kind, TileKind::Door | TileKind::Airlock) {
                    continue;
                }
                let door = Position::new(grid.id, (i % width) as u16, (i / width) as u16, z);
                for (side, _) in beside(door) {
                    doors.entry(side).or_default().push(door);
                }
            }
        }
    }
    for link in grids.docks.links() {
        let (a, b) = (link.parent.position(), link.child.position());
        doors.entry(a).or_default().push(b);
        doors.entry(b).or_default().push(a);
    }
    doors
}

#[cfg(test)]
mod tests {
    use super::super::zones;
    use super::*;
    use crate::game::GameEngine;

    /// Every `step`th walkable tile of the station's level.
    fn spots(engine: &GameEngine, step: usize) -> Vec<Position> {
        let map = &engine.base_level().tile_map;
        let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
        tiles
            .map(|(x, y)| Position::primary(x, y))
            .filter(|&p| can_stand(engine.defs(), engine.grids(), p))
            .step_by(step)
            .collect()
    }

    #[test]
    fn what_is_known_is_what_a_new_search_finds_whatever_changes() {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let from = spots(&engine, 97);
        let mut known = KnownPiles::default();
        let (mut used, mut found) = (0, 0);
        for round in 0..60_u16 {
            // Doors open and shut as the crew go about.
            engine.tick();
            if round % 20 == 10 {
                // Something is built, in the way or not.
                let at = from[usize::from(round) % from.len()];
                let map = &mut engine.base_level_mut().tile_map;
                map.set_tile(at.x, at.y, TileKind::Wall).unwrap();
            }
            let (defs, grids) = (engine.defs(), engine.grids());
            let zones = zones(grids);
            assert!(zones.len() > 4);
            known.refresh(grids, zones.iter().copied());
            let all: Vec<Position> = zones.iter().map(|z| z.0).collect();
            // Now some of them are taken, now others.
            let (n, skip) = (all.len(), usize::from(round % 5));
            let free: Vec<Position> = all.iter().copied().skip(skip).step_by(1 + n / 9).collect();
            for &at in &from {
                let mut searched = false;
                let got = known.nearest(defs, grids, (at, 0), &free, || {
                    searched = true;
                    all.clone()
                });
                assert_eq!(got, nearest(defs, grids, at, &free), "{at:?}, {round}");
                used += usize::from(!searched);
                found += usize::from(got.is_some());
            }
        }
        assert!(used > 100 && found > 100, "{used} {found}");
    }

    #[test]
    fn a_door_that_opens_is_noticed() {
        let mut engine = GameEngine::new_demo_scene();
        let doors: Vec<Position> = doors(engine.grids())
            .into_values()
            .flatten()
            .filter(|d| d.grid == GridId::PRIMARY && d.z == 0)
            .filter(|d| {
                let map = &engine.base_level().tile_map;
                map.tile(d.x, d.y) == Some(TileKind::Door)
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let from = spots(&engine, 211);
        let mut known = KnownPiles::default();
        for open in [false, true, false] {
            for (i, d) in doors.iter().enumerate() {
                let state = TileState::Door {
                    open: open ^ (i % 3 == 0),
                };
                let map = &mut engine.base_level_mut().tile_map;
                map.set_state(d.x, d.y, state).unwrap();
            }
            let (defs, grids) = (engine.defs(), engine.grids());
            let zones = zones(grids);
            known.refresh(grids, zones.iter().copied());
            let all: Vec<Position> = zones.iter().map(|z| z.0).collect();
            for &at in &from {
                let got = known.nearest(defs, grids, (at, 0), &all, || all.clone());
                assert_eq!(got, nearest(defs, grids, at, &all), "{at:?}");
            }
        }
    }
}
