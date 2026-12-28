//! Deterministic A* pathfinding over the tile map.
//!
//! Part of the pure simulation layer: no rendering, no input libraries, no
//! delta time (AGENTS.md Rule #1 and #2).
//!
//! The open set is a `BinaryHeap` ordered by `(f, h, y, x, insertion
//! counter)` with the smallest first, and neighbors are expanded in the fixed
//! order up, right, down, left, so the result is fully deterministic and does
//! not depend on any `HashMap` iteration order.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

use crate::game::defs::Defs;
use crate::game::fast_hash::FastSet;
use crate::game::grid::Grids;
use crate::game::level::Level;
use crate::game::spacewalk;
use crate::game::world::{Position, TileKind, TileMap, TileState};

mod ground;
#[cfg(test)]
mod tests;
mod tiles;
mod toward;

use ground::Ground;
use tiles::PerTile;
pub use toward::{Steps, Toward};

/// Maximum number of tiles that may be expanded before the search gives up.
pub const MAX_SEARCH_NODES: usize = 20_000;

/// Extra step cost for entering a **closed** `Door`.
pub const DOOR_EXTRA_COST: u32 = 3;

/// Extra cost of cycling a sealed airlock, for someone in a suit.
const LOCK_EXTRA_COST: u32 = 8;

/// Four-directional neighbor deltas: up, right, down, left.
const NEIGHBORS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Whether crew can stand on `(x, y)`: the tile kind is `walkable` in
/// `defs` (`tiles.ron`), and it is not a sealed airlock. A door is walkable
/// open or closed (crew open it; [`find_path`] adds the cost of a closed
/// one). Out of bounds is never walkable.
pub fn crew_can_enter(defs: &Defs, map: &TileMap, x: u16, y: u16) -> bool {
    let Some(kind) = map.tile(x, y) else {
        return false;
    };
    defs.tile(kind).walkable
        && !matches!(map.state(x, y), Some(TileState::Airlock { sealed: true }))
}

/// Whether crew can stand on `(x, y)` of `level`: [`crew_can_enter`] on its
/// tiles, and no object ([`crate::game::objects`]) blocks walking there.
pub fn crew_can_stand(defs: &Defs, level: &Level, x: u16, y: u16) -> bool {
    crew_can_enter(defs, &level.tile_map, x, y) && !level.blocked_by_object(x, y)
}

/// Extra cost for entering tile `(x, y)`: its kind's `path_cost`
/// (`tiles.ron`), and `DOOR_EXTRA_COST` for a closed `Door`.
fn enter_cost(defs: &Defs, map: &TileMap, x: u16, y: u16) -> u32 {
    let Some(kind) = map.tile(x, y) else {
        return 0;
    };
    let closed =
        kind == TileKind::Door && matches!(map.state(x, y), Some(TileState::Door { open: false }));
    let door = if closed { DOOR_EXTRA_COST } else { 0 };
    defs.tile(kind).path_cost + door
}

/// A* open-set entry.
///
/// Ordered so that the smallest `(f, h, y, x, counter)` comes first. Because
/// `BinaryHeap` is a max-heap, `Ord` is inverted: `SearchNode` compares
/// "greater" when it should be popped later. `x` and `y` are the node's
/// coordinates in the search's common frame; the counter is unique, so the
/// node itself never takes part in the order.
struct SearchNode<N> {
    f: u32,
    h: u32,
    y: i32,
    x: i32,
    counter: u64,
    node: N,
}

impl<N> SearchNode<N> {
    fn key(&self) -> (u32, u32, i32, i32, u64) {
        (self.f, self.h, self.y, self.x, self.counter)
    }
}

impl<N> PartialEq for SearchNode<N> {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl<N> Eq for SearchNode<N> {}

impl<N> Ord for SearchNode<N> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.key().cmp(&self.key())
    }
}

impl<N> PartialOrd for SearchNode<N> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The best way to a node that [`astar`] knows so far.
#[derive(Clone, Copy)]
struct Reached<N> {
    cost: u32,
    /// `None` for one not reached yet.
    from: Option<N>,
    /// Expanded: its neighbours have been looked at.
    closed: bool,
}

impl<N> Default for Reached<N> {
    fn default() -> Self {
        Self {
            cost: u32::MAX,
            from: None,
            closed: false,
        }
    }
}

/// What [`astar`] walks over.
trait Walk<N> {
    /// Where a node is in one common tile frame: it drives the Manhattan
    /// heuristic and the tie-break order.
    fn coords(&mut self, n: N) -> (i32, i32);
    /// List the nodes one step from `n` with their step cost, in a fixed
    /// order.
    fn steps(&mut self, n: N, out: &mut Vec<(N, u32)>);
    /// What is kept about `n`, as [`Reached::default`] at first.
    fn reached(&mut self, n: N) -> &mut Reached<N>;
}

/// A* from `start` to `goal`.
///
/// The path excludes `start` and includes `goal`. Gives up (returns `None`)
/// after expanding `MAX_SEARCH_NODES` nodes.
fn astar<N: Copy + Eq>(start: N, goal: N, walk: &mut impl Walk<N>) -> Option<Vec<N>> {
    if start == goal {
        return Some(vec![]);
    }
    let goal_at = walk.coords(goal);
    let h_of = |(x, y): (i32, i32)| x.abs_diff(goal_at.0) + y.abs_diff(goal_at.1);

    *walk.reached(start) = Reached {
        cost: 0,
        from: Some(start),
        closed: false,
    };

    let mut counter: u64 = 0;
    let mut open: BinaryHeap<SearchNode<N>> = BinaryHeap::new();
    let (sx, sy) = walk.coords(start);
    let start_h = h_of((sx, sy));
    open.push(SearchNode {
        f: start_h,
        h: start_h,
        y: sy,
        x: sx,
        counter,
        node: start,
    });
    counter += 1;

    let mut expanded: usize = 0;
    let mut next: Vec<(N, u32)> = Vec::with_capacity(5);

    while let Some(SearchNode { node: current, .. }) = open.pop() {
        let here = walk.reached(current);
        if std::mem::replace(&mut here.closed, true) {
            continue;
        }
        let current_g = here.cost;
        expanded += 1;
        if expanded > MAX_SEARCH_NODES {
            return None;
        }
        if current == goal {
            let mut path = Vec::new();
            let mut cur = goal;
            while cur != start {
                path.push(cur);
                cur = walk.reached(cur).from.expect("on the way there");
            }
            path.reverse();
            return Some(path);
        }

        next.clear();
        walk.steps(current, &mut next);
        for &(n, step_cost) in &next {
            let tentative_g = current_g + step_cost;
            let known = walk.reached(n);
            if tentative_g >= known.cost {
                continue;
            }
            known.cost = tentative_g;
            known.from = Some(current);
            let (x, y) = walk.coords(n);
            let h = h_of((x, y));
            open.push(SearchNode {
                f: tentative_g + h,
                h,
                y,
                x,
                counter,
                node: n,
            });
            counter += 1;
        }
    }

    None
}

/// Find a path from `start` to `goal` over the tile map using A* with
/// 4-directional moves and the Manhattan distance heuristic.
///
/// - Step cost is 1, plus the tile's `path_cost` and, for a closed `Door`,
///   `DOOR_EXTRA_COST`.
/// - The path **excludes** `start` and **includes** `goal`.
/// - `start == goal` returns `Some(vec![])`.
/// - A goal tile that cannot be entered, a goal walled off, or more than
///   `MAX_SEARCH_NODES` tiles expanded returns `None`.
pub fn find_path(
    defs: &Defs,
    map: &TileMap,
    start: (u16, u16),
    goal: (u16, u16),
) -> Option<Vec<(u16, u16)>> {
    if start == goal {
        return Some(vec![]);
    }
    if !map.in_bounds(start.0, start.1) || !crew_can_enter(defs, map, goal.0, goal.1) {
        return None;
    }
    let mut walk = MapWalk {
        defs,
        map,
        reached: PerTile::new(map.width(), map.height()),
    };
    astar(start, goal, &mut walk)
}

/// [`find_path`]'s walk: one map, as crew enter its tiles.
struct MapWalk<'a> {
    defs: &'a Defs,
    map: &'a TileMap,
    reached: PerTile<Reached<(u16, u16)>>,
}

impl Walk<(u16, u16)> for MapWalk<'_> {
    fn coords(&mut self, (x, y): (u16, u16)) -> (i32, i32) {
        (i32::from(x), i32::from(y))
    }

    fn steps(&mut self, (x, y): (u16, u16), out: &mut Vec<((u16, u16), u32)>) {
        for (dx, dy) in NEIGHBORS {
            let (Ok(nx), Ok(ny)) = (
                u16::try_from(i32::from(x) + dx),
                u16::try_from(i32::from(y) + dy),
            ) else {
                continue;
            };
            if crew_can_enter(self.defs, self.map, nx, ny) {
                out.push(((nx, ny), 1 + enter_cost(self.defs, self.map, nx, ny)));
            }
        }
    }

    fn reached(&mut self, (x, y): (u16, u16)) -> &mut Reached<(u16, u16)> {
        self.reached.at(x, y)
    }
}

/// Find a path between two positions, across dock links and levels: grids
/// docked together are walked as one. A docked port's outside neighbour is
/// the port on the other grid.
///
/// Moves between levels come from [`vertical::vertical_moves`] (stairs and
/// ladders), each at its way's cost; a step uphill off stairs only ever goes
/// up them. Nobody chooses to fall, and Open can't be entered. Nobody inside
/// chooses to go out into space either ([`find_path_out`]); from a start out
/// there the way may go along the hull ([`spacewalk`]) and in through a sealed
/// airlock.
///
/// The heuristic and tie-breaks use each tile's place in its dock tree's
/// root frame, ignoring the level (every vertical move costs at least 1, so
/// the heuristic still never overestimates). On a single level with no
/// stairs or ladders this gives exactly [`find_path`]'s path. A goal on a
/// grid outside the start's dock tree returns `None`.
pub fn find_path_across(
    grids: &Grids,
    defs: &Defs,
    start: Position,
    goal: Position,
) -> Option<Vec<Position>> {
    find_path_out(grids, defs, start, goal, false)
}

/// As [`find_path_across`]; the way may go out into space, along the hull
/// and through sealed airlocks for someone dressed for it (`out`:
/// [`spacewalk::is_suited`]).
pub fn find_path_out(
    grids: &Grids,
    defs: &Defs,
    start: Position,
    goal: Position,
    out: bool,
) -> Option<Vec<Position>> {
    if start == goal {
        return Some(vec![]);
    }
    let docks = &grids.docks;
    if docks.root(start.grid) != docks.root(goal.grid) || !ground::is_on(grids, start) {
        return None;
    }
    let goal_level = grids.get(goal.grid)?.level(goal.z)?;
    let out = out || spacewalk::is_outside(grids, start);
    if !crew_can_stand(defs, goal_level, goal.x, goal.y)
        && !(out && spacewalk::can_stay(grids, defs, goal))
    {
        return None;
    }
    astar(start, goal, &mut Ground::new(grids, defs, start, out))
}

impl Walk<Position> for Ground<'_, Reached<Position>> {
    fn coords(&mut self, p: Position) -> (i32, i32) {
        self.root_tile(p)
    }

    fn steps(&mut self, p: Position, out: &mut Vec<(Position, u32)>) {
        self.steps_from(p, out);
    }

    fn reached(&mut self, p: Position) -> &mut Reached<Position> {
        self.kept(p)
    }
}

/// The path to the nearest place, by step cost, where `is_goal` holds,
/// walked as [`find_path_across`] walks: excludes `start`, includes the
/// place found; empty if `start` is one. Gives up (`None`) when none is
/// found within `max_nodes` places looked at, so a search from a big
/// hazard stays cheap. Ties go to the place reached first (steps are
/// tried in a fixed order), so the result is deterministic.
pub fn find_nearest_across(
    grids: &Grids,
    defs: &Defs,
    start: Position,
    max_nodes: usize,
    is_goal: impl FnMut(Position) -> bool,
) -> Option<Vec<Position>> {
    find_nearest_avoiding(grids, defs, start, max_nodes, |_| false, is_goal)
}

/// As [`find_nearest_across`], never over a place `avoid` holds for.
pub fn find_nearest_avoiding(
    grids: &Grids,
    defs: &Defs,
    start: Position,
    max_nodes: usize,
    avoid: impl Fn(Position) -> bool,
    is_goal: impl FnMut(Position) -> bool,
) -> Option<Vec<Position>> {
    find_nearest(grids, defs, (start, false), max_nodes, avoid, is_goal)
}

/// As [`find_nearest_across`], for someone dressed for space
/// ([`find_path_out`]).
pub fn find_nearest_out(
    grids: &Grids,
    defs: &Defs,
    start: Position,
    max_nodes: usize,
    is_goal: impl FnMut(Position) -> bool,
) -> Option<Vec<Position>> {
    find_nearest(grids, defs, (start, true), max_nodes, |_| false, is_goal)
}

/// The search behind [`find_nearest_avoiding`], from `start`; `out` as in
/// [`find_path_out`].
pub(crate) fn find_nearest(
    grids: &Grids,
    defs: &Defs,
    (start, out): (Position, bool),
    max_nodes: usize,
    avoid: impl Fn(Position) -> bool,
    mut is_goal: impl FnMut(Position) -> bool,
) -> Option<Vec<Position>> {
    if !ground::is_on(grids, start) {
        return is_goal(start).then(Vec::new);
    }
    let mut ground: Ground<Costs> = Ground::new(grids, defs, start, out);
    // Each place reached: where it is and the index it came from.
    let mut nodes: Vec<(Position, u32)> = vec![(start, 0)];
    ground.kept(start).best = 0;
    // The nodes to look at, by cost and then in the order they were
    // reached: a queue for each cost from `cost` on, the first at the front.
    // Steps cost little, so there are never many.
    let mut open: VecDeque<Vec<u32>> = VecDeque::from([vec![0]]);
    let mut cost = 0;
    let mut looked_at = 0;
    let mut next: Vec<(Position, u32)> = Vec::with_capacity(5);
    while let Some(front) = open.front() {
        let mut i = 0;
        // More may come to the front as it is gone through.
        let mut len = front.len();
        while i < len {
            let node = open[0][i];
            i += 1;
            let p = nodes[node as usize].0;
            if std::mem::replace(&mut ground.kept(p).done, true) {
                continue;
            }
            looked_at += 1;
            if is_goal(p) {
                let mut path = Vec::new();
                let mut at = node;
                while at != 0 {
                    let (place, from) = nodes[at as usize];
                    path.push(place);
                    at = from;
                }
                path.reverse();
                return Some(path);
            }
            if looked_at >= max_nodes {
                return None;
            }
            next.clear();
            ground.steps_from(p, &mut next);
            for &(n, step) in &next {
                let to = cost + step;
                if ground.kept(n).best <= to || avoid(n) {
                    continue;
                }
                ground.kept(n).best = to;
                while open.len() <= step as usize {
                    open.push_back(Vec::new());
                }
                open[step as usize].push(nodes.len() as u32);
                nodes.push((n, node));
            }
            len = open[0].len();
        }
        open.pop_front();
        cost += 1;
    }
    None
}

/// What [`find_nearest_avoiding`] keeps about a place.
#[derive(Clone, Copy)]
struct Costs {
    /// The least it costs to get there, as far as is known.
    best: u32,
    /// Looked at.
    done: bool,
}

impl Default for Costs {
    fn default() -> Self {
        Self {
            best: u32::MAX,
            done: false,
        }
    }
}

/// Everywhere crew can walk to from `start`, itself too; `None` when that is
/// more than [`MAX_SEARCH_NODES`] places. Nobody at any of them can walk
/// where someone at `start` can't (all of them inside, or all outside).
pub fn walkable_from(grids: &Grids, defs: &Defs, start: Position) -> Option<FastSet<Position>> {
    let mut places = FastSet::default();
    find_nearest_across(grids, defs, start, MAX_SEARCH_NODES, |p| {
        places.insert(p);
        false
    });
    (places.len() < MAX_SEARCH_NODES).then_some(places)
}
