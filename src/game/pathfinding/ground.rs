//! [`Ground`]: the levels a search walks over, each looked up once, with
//! what the search keeps about their tiles.
//!
//! Where crew can step to is said by [`steps_across`]. Nearly every tile is
//! nowhere near a dock, stairs or a ladder, though, and there the four tiles
//! around are all there is to ask about: [`Ground::steps_from`] does so off
//! the level's lists, and leaves the rest to it.

use super::tiles::PerTile;
use super::{crew_can_stand, enter_cost, DOOR_EXTRA_COST, LOCK_EXTRA_COST, NEIGHBORS};
use crate::game::defs::Defs;
use crate::game::grid::{GridId, Grids};
use crate::game::heading::Heading;
use crate::game::level::Level;
use crate::game::spacewalk;
use crate::game::vertical;
use crate::game::world::{Position, TileKind, TileState};

/// Whether `p` is a tile of a level there is: a search starts from no other
/// place.
pub(super) fn is_on(grids: &Grids, p: Position) -> bool {
    let level = grids.get(p.grid).and_then(|g| g.level(p.z));
    level.is_some_and(|l| l.tile_map.in_bounds(p.x, p.y))
}

/// The levels a search came to, and a `T` for each of their tiles.
pub(super) struct Ground<'a, T> {
    grids: &'a Grids,
    defs: &'a Defs,
    /// Whether the way may go along the hull and through sealed airlocks: the
    /// search starts out in space, or is for someone in a suit.
    outside: bool,
    /// Whether crew walk on each tile kind, and what entering one costs, by
    /// `kind as usize`.
    kinds: [(bool, u32); TileKind::ALL.len()],
    levels: Vec<Known<'a, T>>,
    /// Which of `levels` was asked for last: nearly always the next too.
    last: usize,
}

/// One level the search came to.
struct Known<'a, T> {
    grid: GridId,
    z: i16,
    level: &'a Level,
    width: usize,
    tiles: &'a [TileKind],
    states: &'a [Option<TileState>],
    /// The tiles of the level beneath, whose stairs lead up here.
    beneath: Option<&'a [TileKind]>,
    /// Whether any dock joins the grid to another.
    docked: bool,
    /// Whether objects stand in the way somewhere on it.
    objects: bool,
    /// Where its tile `(0, 0)` is in its dock tree's root frame, and how far
    /// a step along `x`, and along `y`, goes there.
    root: [(i32, i32); 3],
    kept: PerTile<T>,
}

impl<'a, T: Clone + Default> Ground<'a, T> {
    /// The ground of a search from `start`, for someone who may go `out`.
    pub fn new(grids: &'a Grids, defs: &'a Defs, start: Position, out: bool) -> Self {
        let mut kinds = [(false, 0); TileKind::ALL.len()];
        for kind in TileKind::ALL {
            let def = defs.tile(kind);
            kinds[kind as usize] = (def.walkable, 1 + def.path_cost);
        }
        Self {
            grids,
            defs,
            outside: out || spacewalk::is_outside(grids, start),
            kinds,
            levels: Vec::new(),
            last: 0,
        }
    }

    /// The level `p` is on, looked up when the search first comes to it.
    /// Every place a search asks about is on a level there is.
    fn known(&mut self, p: Position) -> &mut Known<'a, T> {
        let is_it = |k: &Known<T>| (k.grid, k.z) == (p.grid, p.z);
        if !self.levels.get(self.last).is_some_and(is_it) {
            self.last = match self.levels.iter().position(is_it) {
                Some(i) => i,
                None => {
                    self.levels.push(Known::new(self.grids, p));
                    self.levels.len() - 1
                }
            };
        }
        &mut self.levels[self.last]
    }

    /// What the search keeps about `p`.
    pub fn kept(&mut self, p: Position) -> &mut T {
        self.known(p).kept.at(p.x, p.y)
    }

    /// Where `p` is in its dock tree's root frame
    /// ([`crate::game::dock::Docks::to_root_tile`]).
    pub fn root_tile(&mut self, p: Position) -> (i32, i32) {
        let [from, x, y] = self.known(p).root;
        let (px, py) = (i32::from(p.x), i32::from(p.y));
        (from.0 + px * x.0 + py * y.0, from.1 + px * x.1 + py * y.1)
    }

    /// [`steps_across`] from `p`.
    pub fn steps_from(&mut self, p: Position, out: &mut Vec<(Position, u32)>) {
        let (grids, defs, outside, kinds) = (self.grids, self.defs, self.outside, self.kinds);
        let known = self.known(p);
        if outside || !known.is_plain(grids, p) {
            steps_across(grids, defs, outside, p, out);
            return;
        }
        for (dx, dy) in NEIGHBORS {
            let (x, y) = (i32::from(p.x) + dx, i32::from(p.y) + dy);
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                continue;
            };
            let n = p.with_xy(x, y);
            if let Some(cost) = known.entering(grids, defs, &kinds, n) {
                out.push((n, cost));
            }
        }
    }

    /// Leave the hull and sealed airlocks alone, wherever the search starts.
    pub fn stay_inside(&mut self) {
        self.outside = false;
    }

    /// The places with a step to `p` for someone inside, with its cost:
    /// [`Self::steps_from`] turned round. Nobody walks over some of them (a
    /// wall), but someone may stand there to start with. From one nobody
    /// walks over themselves, none.
    pub fn steps_onto(&mut self, p: Position, out: &mut Vec<(Position, u32)>) {
        let (grids, defs, kinds) = (self.grids, self.defs, self.kinds);
        let known = self.known(p);
        let Some(cost) = known.entering(grids, defs, &kinds, p) else {
            return;
        };
        // Near stairs, ladders and docks a step there may have none back.
        let mut there = Vec::new();
        let mut leads = |q: Position| {
            there.clear();
            steps_across(grids, defs, false, q, &mut there);
            let onto = there.iter().filter(|(n, _)| *n == p);
            onto.map(|&(_, cost)| cost).min().map(|cost| (q, cost))
        };
        if known.is_plain(grids, p) {
            for (dx, dy) in NEIGHBORS {
                let (x, y) = (i32::from(p.x) + dx, i32::from(p.y) + dy);
                let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                    continue;
                };
                let q = p.with_xy(x, y);
                if known.index(x, y).is_none() {
                    continue;
                }
                match known.is_plain(grids, q) {
                    true => out.push((q, cost)),
                    false => out.extend(leads(q)),
                }
            }
            return;
        }
        let around = NEIGHBORS
            .into_iter()
            .filter_map(|(dx, dy)| grids.docks.neighbour(p, (dx as i8, dy as i8)));
        let ways = vertical::vertical_moves(grids, defs, p);
        let around = around.chain(ways.into_iter().map(|(q, _)| q));
        out.extend(around.filter(|&q| is_on(grids, q)).filter_map(&mut leads));
    }
}

impl<'a, T: Clone + Default> Known<'a, T> {
    fn new(grids: &'a Grids, p: Position) -> Self {
        let grid = grids.get(p.grid).expect("the search is on a grid");
        let level = grid.level(p.z).expect("the search is on a level");
        let map = &level.tile_map;
        let (tiles, states) = map.cells();
        let beneath = p.z.checked_sub(1).and_then(|z| grid.level(z));
        let at = |x, y| grids.docks.to_root_tile(p.grid, x, y);
        let (from, x, y) = (at(0, 0), at(1, 0), at(0, 1));
        Self {
            grid: p.grid,
            z: p.z,
            level,
            width: usize::from(map.width()),
            tiles,
            states,
            beneath: beneath.map(|l| l.tile_map.cells().0),
            docked: grids
                .docks
                .links()
                .iter()
                .any(|l| l.sides(p.grid).is_some()),
            objects: level.any_blocked_by_objects(),
            root: [
                from,
                (x.0 - from.0, x.1 - from.1),
                (y.0 - from.0, y.1 - from.1),
            ],
            kept: PerTile::new(map.width(), map.height()),
        }
    }

    /// What it costs to enter `n`, a tile of this level, from beside it;
    /// `None` where crew can't. `kinds` are [`Ground::kinds`].
    #[inline]
    fn entering(
        &self,
        grids: &Grids,
        defs: &Defs,
        kinds: &[(bool, u32); TileKind::ALL.len()],
        n: Position,
    ) -> Option<u32> {
        let i = self.index(n.x, n.y)?;
        let (kind, state) = (self.tiles[i], self.states[i]);
        let (walkable, cost) = kinds[kind as usize];
        let sealed = matches!(state, Some(TileState::Airlock { sealed: true }));
        if walkable && !sealed && !(self.objects && self.level.blocked_by_object(n.x, n.y)) {
            let closed =
                kind == TileKind::Door && matches!(state, Some(TileState::Door { open: false }));
            return Some(cost + if closed { DOOR_EXTRA_COST } else { 0 });
        }
        // Crew cycle an airlock as they open a door.
        ((sealed || self.docked) && crate::game::airlock::crew_would_open(grids, defs, n))
            .then_some(cost + DOOR_EXTRA_COST)
    }

    /// Where tile `(x, y)` is in the lists; `None` off the map.
    fn index(&self, x: u16, y: u16) -> Option<usize> {
        let i = usize::from(y) * self.width + usize::from(x);
        (usize::from(x) < self.width && i < self.tiles.len()).then_some(i)
    }

    /// Whether every step from `p` is to a tile beside it, on the level: it
    /// is no docked port, has no stairs or ladder and is no landing.
    fn is_plain(&self, grids: &Grids, p: Position) -> bool {
        let Some(i) = self.index(p.x, p.y) else {
            return false;
        };
        if matches!(self.tiles[i], TileKind::Stairs | TileKind::Ladder) {
            return false;
        }
        if self.docked && grids.docks.link_at(p).is_some() {
            return false;
        }
        // The levels of a grid are all of one size.
        let stairs = |i: Option<usize>| {
            let kind = i.and_then(|i| self.beneath?.get(i));
            kind == Some(&TileKind::Stairs)
        };
        self.beneath.is_none()
            || ![
                i.checked_sub(1),
                Some(i + 1),
                i.checked_sub(self.width),
                Some(i + self.width),
            ]
            .into_iter()
            .any(stairs)
    }
}

/// The places crew can step to from `p`, with each step's cost, in a fixed
/// order: across dock links and levels, as [`super::find_path_across`] walks;
/// along the hull too, and in and out through sealed airlocks, when `outside`.
pub(super) fn steps_across(
    grids: &Grids,
    defs: &Defs,
    outside: bool,
    p: Position,
    out: &mut Vec<(Position, u32)>,
) {
    let docks = &grids.docks;
    let uphill = grids
        .get(p.grid)
        .and_then(|g| vertical::stairs_uphill(g, p));
    for (dx, dy) in NEIGHBORS {
        if uphill.is_some() && Heading::from_offset(dx as i8, dy as i8) == uphill {
            continue;
        }
        let Some(n) = docks.neighbour(p, (dx as i8, dy as i8)) else {
            continue;
        };
        let Some(level) = grids.get(n.grid).and_then(|g| g.level(n.z)) else {
            continue;
        };
        if crew_can_stand(defs, level, n.x, n.y) {
            out.push((n, 1 + enter_cost(defs, &level.tile_map, n.x, n.y)));
        } else if crate::game::airlock::crew_would_open(grids, defs, n) {
            // Crew cycle an airlock as they open a door.
            let cost = enter_cost(defs, &level.tile_map, n.x, n.y) + DOOR_EXTRA_COST;
            out.push((n, 1 + cost));
        } else if outside && spacewalk::can_step(grids, defs, p, n) {
            out.push((n, 1));
        } else if outside && spacewalk::through_lock(grids, defs, n) {
            out.push((n, 1 + LOCK_EXTRA_COST));
        }
    }
    for (n, way) in vertical::vertical_moves(grids, defs, p) {
        out.push((n, way.path_cost()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    #[test]
    fn steps_off_the_lists_are_those_worked_out_tile_by_tile() {
        // Docked grids, stairs, ladders, doors, objects and airlocks.
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..30 {
            engine.tick();
        }
        let (grids, defs) = (engine.grids(), engine.defs());
        let (mut plain, mut other) = (0, 0);
        for grid in grids.iter() {
            for (z, level) in grid.levels.iter() {
                let map = &level.tile_map;
                for i in 0..map.cells().0.len() {
                    let (x, y) = (i % usize::from(map.width()), i / usize::from(map.width()));
                    let p = Position::new(grid.id, x as u16, y as u16, z);
                    let mut ground: Ground<u8> = Ground::new(grids, defs, p, false);
                    let (mut quick, mut slow) = (Vec::new(), Vec::new());
                    for outside in [false, true] {
                        ground.outside = outside;
                        quick.clear();
                        slow.clear();
                        ground.steps_from(p, &mut quick);
                        steps_across(grids, defs, outside, p, &mut slow);
                        assert_eq!(quick, slow, "{p:?}");
                    }
                    let (rx, ry) = ground.root_tile(p);
                    let root = grids.docks.to_root_tile(p.grid, x as i32, y as i32);
                    assert_eq!((rx, ry), root);
                    match ground.known(p).is_plain(grids, p) {
                        true => plain += 1,
                        false => other += 1,
                    }
                }
            }
        }
        assert!(plain > 10_000 && other > 10, "{plain} {other}");
    }
}
