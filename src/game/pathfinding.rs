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
use std::collections::hash_map::Entry;
use std::collections::BinaryHeap;
use std::hash::Hash;

use crate::game::defs::Defs;
use crate::game::fast_hash::{FastMap, FastSet};
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::level::Level;
use crate::game::spacewalk;
use crate::game::vertical;
use crate::game::world::{Position, TileKind, TileMap, TileState};

/// Maximum number of tiles that may be expanded before the search gives up.
pub const MAX_SEARCH_NODES: usize = 20_000;

/// Extra step cost for entering a **closed** `Door`.
pub const DOOR_EXTRA_COST: u32 = 3;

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

/// A node [`astar`] has reached: the best way there so far.
struct Reached<N> {
    cost: u32,
    from: N,
    /// Expanded: its neighbours have been looked at.
    closed: bool,
}

/// A* from `start` to `goal`.
///
/// - `coords` places a node in one common tile frame: it drives the
///   Manhattan heuristic and the tie-break order.
/// - `neighbours` lists the nodes one step away with their step cost, in a
///   fixed order.
///
/// The path excludes `start` and includes `goal`. Gives up (returns `None`)
/// after expanding `MAX_SEARCH_NODES` nodes. Hash maps are only looked up,
/// never iterated, so the result is deterministic.
fn astar<N: Copy + Eq + Hash>(
    start: N,
    goal: N,
    coords: impl Fn(N) -> (i32, i32),
    mut neighbours: impl FnMut(N, &mut Vec<(N, u32)>),
) -> Option<Vec<N>> {
    if start == goal {
        return Some(vec![]);
    }
    let goal_at = coords(goal);
    let h_of = |n: N| {
        let (x, y) = coords(n);
        x.abs_diff(goal_at.0) + y.abs_diff(goal_at.1)
    };

    let mut reached: FastMap<N, Reached<N>> = FastMap::default();
    let first = Reached {
        cost: 0,
        from: start,
        closed: false,
    };
    reached.insert(start, first);

    let mut counter: u64 = 0;
    let mut open: BinaryHeap<SearchNode<N>> = BinaryHeap::new();
    let start_h = h_of(start);
    let (sx, sy) = coords(start);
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
        let here = reached.get_mut(&current).expect("in the open set");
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
                cur = reached[&cur].from;
            }
            path.reverse();
            return Some(path);
        }

        next.clear();
        neighbours(current, &mut next);
        for &(n, step_cost) in &next {
            let tentative_g = current_g + step_cost;
            let better = Reached {
                cost: tentative_g,
                from: current,
                closed: false,
            };
            match reached.entry(n) {
                Entry::Vacant(new) => {
                    new.insert(better);
                }
                Entry::Occupied(known) if tentative_g >= known.get().cost => continue,
                Entry::Occupied(mut known) => {
                    let closed = known.get().closed;
                    known.insert(Reached { closed, ..better });
                }
            }
            let h = h_of(n);
            let (x, y) = coords(n);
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
    if !crew_can_enter(defs, map, goal.0, goal.1) {
        return None;
    }
    astar(
        start,
        goal,
        |(x, y)| (i32::from(x), i32::from(y)),
        |(x, y), out| {
            for (dx, dy) in NEIGHBORS {
                let (Ok(nx), Ok(ny)) = (
                    u16::try_from(i32::from(x) + dx),
                    u16::try_from(i32::from(y) + dy),
                ) else {
                    continue;
                };
                if crew_can_enter(defs, map, nx, ny) {
                    out.push(((nx, ny), 1 + enter_cost(defs, map, nx, ny)));
                }
            }
        },
    )
}

/// Find a path between two positions, across dock links and levels: grids
/// docked together are walked as one. A docked port's outside neighbour is
/// the port on the other grid.
///
/// Moves between levels come from [`vertical::vertical_moves`] (stairs and
/// ladders), each at its way's cost; a step uphill off stairs only ever goes
/// up them. Nobody chooses to fall, and Open can't be entered. Nobody inside
/// chooses to go out into space either; from a start out there the way may
/// go along the hull ([`spacewalk`]).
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
    if start == goal {
        return Some(vec![]);
    }
    let docks = &grids.docks;
    if docks.root(start.grid) != docks.root(goal.grid) {
        return None;
    }
    let goal_level = grids.get(goal.grid)?.level(goal.z)?;
    if !crew_can_stand(defs, goal_level, goal.x, goal.y) {
        return None;
    }
    let outside = spacewalk::is_outside(grids, start);
    astar(
        start,
        goal,
        |p: Position| docks.to_root_tile(p.grid, i32::from(p.x), i32::from(p.y)),
        |p, out| steps_across(grids, defs, outside, p, out),
    )
}

/// The places crew can step to from `p`, with each step's cost, in a fixed
/// order: across dock links and levels, as [`find_path_across`] walks;
/// along the hull too when `outside`.
fn steps_across(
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
        }
    }
    for (n, way) in vertical::vertical_moves(grids, defs, p) {
        out.push((n, way.path_cost()));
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
    mut is_goal: impl FnMut(Position) -> bool,
) -> Option<Vec<Position>> {
    use std::cmp::Reverse;
    let outside = spacewalk::is_outside(grids, start);
    // Each place reached: where it is and the index it came from.
    let mut nodes: Vec<(Position, usize)> = vec![(start, 0)];
    let mut best: FastMap<Position, u32> = FastMap::default();
    best.insert(start, 0);
    let mut done: FastSet<Position> = FastSet::default();
    let mut open: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::from([Reverse((0, 0))]);
    let mut next: Vec<(Position, u32)> = Vec::with_capacity(5);
    while let Some(Reverse((cost, i))) = open.pop() {
        let p = nodes[i].0;
        if !done.insert(p) {
            continue;
        }
        if is_goal(p) {
            let mut path = Vec::new();
            let mut at = i;
            while at != 0 {
                path.push(nodes[at].0);
                at = nodes[at].1;
            }
            path.reverse();
            return Some(path);
        }
        if done.len() >= max_nodes {
            return None;
        }
        next.clear();
        steps_across(grids, defs, outside, p, &mut next);
        for &(n, step) in &next {
            let to = cost + step;
            if best.get(&n).is_some_and(|&b| b <= to) || avoid(n) {
                continue;
            }
            best.insert(n, to);
            nodes.push((n, i));
            open.push(Reverse((to, nodes.len() - 1)));
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_10x10() -> TileMap {
        TileMap::filled(10, 10, TileKind::Floor)
    }

    #[test]
    fn the_nearest_place_found_is_the_closest_by_steps_and_the_search_is_capped() {
        let defs = crate::game::defs::Defs::builtin();
        let mut engine = crate::game::GameEngine::new_with_test_room();
        let map = &mut engine.base_level_mut().tile_map;
        // A wall between (2, 4) and the goal at (4, 4): the way round is longer.
        for y in 2..=6 {
            map.set_tile(3, y, TileKind::Wall).unwrap();
        }
        let grids = engine.grids();
        let start = Position::primary(2, 4);
        let goals = [Position::primary(4, 4), Position::primary(2, 8)];
        let way = find_nearest_across(grids, defs, start, 1000, |p| goals.contains(&p))
            .expect("one is in reach");
        assert_eq!(
            way.last(),
            Some(&Position::primary(2, 8)),
            "four steps, not six"
        );
        assert_eq!(way.len(), 4);
        let here = find_nearest_across(grids, defs, start, 1000, |p| p == start);
        assert_eq!(here, Some(vec![]));
        let capped = find_nearest_across(grids, defs, start, 3, |p| goals.contains(&p));
        assert_eq!(capped, None, "gave up");
    }

    #[test]
    fn crew_never_choose_to_step_onto_open() {
        let mut map = empty_10x10();
        map.set_tile(5, 5, TileKind::Open).unwrap();
        assert!(!crew_can_enter(
            crate::game::defs::Defs::builtin(),
            &map,
            5,
            5
        ));
        let path = find_path(crate::game::defs::Defs::builtin(), &map, (4, 5), (6, 5))
            .expect("a way round");
        assert!(!path.contains(&(5, 5)));
    }

    #[test]
    fn crew_go_round_a_broken_window_unless_it_is_the_only_way() {
        let defs = crate::game::defs::Defs::builtin();
        let mut map = empty_10x10();
        for y in 0..10 {
            map.set_tile(5, y, TileKind::Wall).unwrap();
        }
        map.set_tile(5, 5, TileKind::BrokenWindow).unwrap();
        let through = find_path(defs, &map, (4, 5), (6, 5)).expect("the only way");
        assert!(through.contains(&(5, 5)));
        map.set_tile(5, 0, TileKind::Floor).unwrap();
        let round = find_path(defs, &map, (4, 5), (6, 5)).expect("a way round");
        assert!(!round.contains(&(5, 5)));
    }

    #[test]
    fn path_10x10_room_length_14() {
        let map = empty_10x10();
        let path = find_path(crate::game::defs::Defs::builtin(), &map, (1, 1), (8, 8))
            .expect("path should exist");
        assert_eq!(path.len(), 14, "Manhattan distance from (1,1) to (8,8)");
        assert_eq!(path.last(), Some(&(8, 8)), "path ends at goal");
        // Every step is a 4-neighbor
        let mut prev = (1, 1);
        for &step in &path {
            assert!(
                step.0.abs_diff(prev.0) + step.1.abs_diff(prev.1) == 1,
                "step {:?} is not a 4-neighbor of {:?}",
                step,
                prev
            );
            prev = step;
        }
    }

    #[test]
    fn start_equals_goal() {
        let map = empty_10x10();
        assert_eq!(
            find_path(crate::game::defs::Defs::builtin(), &map, (5, 5), (5, 5)),
            Some(vec![])
        );
    }

    #[test]
    fn goal_inside_wall_returns_none() {
        let mut map = empty_10x10();
        let _ = map.set_tile(5, 5, TileKind::Wall);
        assert_eq!(
            find_path(crate::game::defs::Defs::builtin(), &map, (1, 1), (5, 5)),
            None
        );
    }

    #[test]
    fn goal_walled_off_returns_none() {
        let mut map = empty_10x10();
        // Surround (5,5) with walls so it cannot be entered.
        for (x, y) in [(4, 5), (6, 5), (5, 4), (5, 6)] {
            let _ = map.set_tile(x, y, TileKind::Wall);
        }
        assert_eq!(
            find_path(crate::game::defs::Defs::builtin(), &map, (1, 1), (5, 5)),
            None
        );
    }

    #[test]
    fn determinism_pinned_path() {
        let map = empty_10x10();
        let mut paths = Vec::new();
        for _ in 0..100 {
            paths.push(find_path(
                crate::game::defs::Defs::builtin(),
                &map,
                (1, 1),
                (5, 5),
            ));
        }
        let first = &paths[0];
        for p in &paths {
            assert_eq!(p, first, "path must be deterministic");
        }
        // Pin the exact path (tie-breaking must be fixed).
        let expected: Vec<(u16, u16)> = vec![
            (2, 1),
            (3, 1),
            (4, 1),
            (5, 1),
            (5, 2),
            (5, 3),
            (5, 4),
            (5, 5),
        ];
        assert_eq!(
            paths[0].clone(),
            Some(expected.clone()),
            "exact path should match pinned tie-broken route"
        );
    }

    #[test]
    fn node_limit_none_in_under_one_second() {
        let mut map = TileMap::filled(180, 180, TileKind::Floor);
        // Wall off a target region completely.
        for y in 90..=94 {
            for x in 90..=94 {
                let _ = map.set_tile(x, y, TileKind::Wall);
            }
        }
        let start = std::time::Instant::now();
        let result = find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (92, 92));
        let elapsed = start.elapsed();
        assert!(result.is_none(), "walled-off target should be unreachable");
        assert!(
            elapsed.as_secs_f64() < 1.0,
            "node limit test should finish in under 1s, took {:?}",
            elapsed
        );
    }

    #[test]
    fn door_cost_prefers_longer_open_route() {
        // 6x6 all-floor map with a closed Door at (2,2).
        // Direct route: (0,2)->(1,2)->(2,2 door)->(3,2) = 3 steps.
        // Around route (avoid door): (0,2)->(0,1)->(1,1)->(2,1)->(3,1)->(3,2) = 5 steps.
        //
        // Closed door: direct cost = 3 + 3 = 6, around = 5 -> around preferred.
        // Open door:   direct cost = 3, around = 5 -> direct preferred.
        let mut map = TileMap::filled(6, 6, TileKind::Floor);
        let _ = map.set_tile(2, 2, TileKind::Door);

        let start = (0, 2);
        let goal = (3, 2);

        let path_closed = find_path(crate::game::defs::Defs::builtin(), &map, start, goal)
            .expect("path should exist");
        assert_eq!(
            path_closed.len(),
            5,
            "closed door: longer open route preferred"
        );
        assert!(
            !path_closed.contains(&(2, 2)),
            "closed door route must avoid the door tile"
        );

        let _ = map.set_state(2, 2, TileState::Door { open: true });
        let path_open = find_path(crate::game::defs::Defs::builtin(), &map, start, goal)
            .expect("path should exist");
        assert_eq!(
            path_open,
            vec![(1, 2), (2, 2), (3, 2)],
            "open door: shorter through-door route taken"
        );
    }

    fn demo_station_map() -> TileMap {
        let mut map = TileMap::filled(
            TileMap::DEMO_ROOM_WIDTH,
            TileMap::DEMO_ROOM_HEIGHT,
            TileKind::Floor,
        );
        crate::game::demo_scene::build_demo_station(&mut map);
        map
    }

    #[test]
    fn demo_path_through_closed_door() {
        let map = demo_station_map();
        // SE room's only entrance is the closed Door at (103, 93).
        let path = find_path(
            crate::game::defs::Defs::builtin(),
            &map,
            (90, 90),
            (103, 100),
        )
        .expect("path into SE room should exist");
        assert!(
            path.contains(&(103, 93)),
            "path must go through the closed Door at (103, 93)"
        );
        assert_eq!(path.last(), Some(&(103, 100)), "path ends at the goal");
    }

    #[test]
    fn demo_path_past_sealed_airlock_returns_none() {
        let map = demo_station_map();
        // (117, 90) is outside the hull past the sealed airlock at (116, 90).
        assert_eq!(
            find_path(
                crate::game::defs::Defs::builtin(),
                &map,
                (90, 90),
                (117, 90)
            ),
            None
        );
    }

    #[test]
    fn space_tile_blocks_pathfinding() {
        // A 5-wide corridor of Floor with a 1-wide Space gap at x=2.
        let mut map = TileMap::filled(5, 1, TileKind::Floor);
        let _ = map.set_tile(2, 0, TileKind::Space);
        // No path across the Space gap.
        assert_eq!(
            find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (4, 0)),
            None
        );
        // But each side is reachable from its own side.
        assert_eq!(
            find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (1, 0)),
            Some(vec![(1, 0)])
        );
        assert_eq!(
            find_path(crate::game::defs::Defs::builtin(), &map, (3, 0), (4, 0)),
            Some(vec![(4, 0)])
        );
    }

    #[test]
    fn path_goes_around_space_tile() {
        // A 3x3 Floor block with Space in the center; path from one corner
        // to the opposite corner must go around the Space tile.
        let mut map = TileMap::filled(3, 3, TileKind::Floor);
        let _ = map.set_tile(1, 1, TileKind::Space);
        let path = find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (2, 2))
            .expect("path should exist around Space");
        assert!(
            !path.contains(&(1, 1)),
            "path must not cross the Space tile"
        );
        assert_eq!(path.last(), Some(&(2, 2)));
    }
}
