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
use std::collections::BinaryHeap;

use crate::game::world::{TileKind, TileMap, TileState};

/// Maximum number of tiles that may be expanded before the search gives up.
pub const MAX_SEARCH_NODES: usize = 20_000;

/// Extra step cost for entering a **closed** `Door`.
pub const DOOR_EXTRA_COST: u32 = 3;

/// Four-directional neighbor deltas: up, right, down, left.
const NEIGHBORS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Passability rule for crew.
///
/// - Wall: blocked.
/// - Space: blocked (it is the void outside a station).
/// - Sealed Airlock: blocked; an unsealed one is passable.
/// - Out of bounds: blocked.
/// - Door: passable whether open or closed (the extra cost for a closed door
///   is applied by [`find_path`]).
/// - Every other tile kind: passable (Floor, Ground, Subfloor, Machine,
///   Storage, Cable).
pub fn crew_can_enter(map: &TileMap, x: u16, y: u16) -> bool {
    if !map.in_bounds(x, y) {
        return false;
    }
    match map.tile(x, y) {
        Some(TileKind::Wall) => false,
        Some(TileKind::Space) => false,
        Some(TileKind::Door) => true,
        Some(TileKind::Airlock) => match map.state(x, y) {
            Some(TileState::Airlock { sealed }) => !sealed,
            _ => true,
        },
        Some(_) => true, // Floor, Ground, Subfloor, Machine, Storage, Cable
        None => false,
    }
}

/// Extra cost for entering tile `(x, y)`: `DOOR_EXTRA_COST` for a closed
/// `Door`, otherwise `0`.
fn door_enter_cost(map: &TileMap, x: u16, y: u16) -> u32 {
    if map.tile(x, y) != Some(TileKind::Door) {
        return 0;
    }
    match map.state(x, y) {
        Some(TileState::Door { open }) => {
            if open {
                0
            } else {
                DOOR_EXTRA_COST
            }
        }
        _ => 0,
    }
}

fn manhattan(a: (u16, u16), b: (u16, u16)) -> u32 {
    (a.0.abs_diff(b.0) + a.1.abs_diff(b.1)).into()
}

/// A* open-set entry.
///
/// Ordered so that the smallest `(f, h, y, x, counter)` comes first. Because
/// `BinaryHeap` is a max-heap, `Ord` is inverted: `SearchNode` compares
/// "greater" when it should be popped later.
#[derive(Eq, PartialEq)]
struct SearchNode {
    f: u32,
    h: u32,
    y: u16,
    x: u16,
    counter: u64,
}

impl Ord for SearchNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .cmp(&self.f)
            .then(other.h.cmp(&self.h))
            .then(other.y.cmp(&self.y))
            .then(other.x.cmp(&self.x))
            .then(other.counter.cmp(&self.counter))
    }
}

impl PartialOrd for SearchNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Find a path from `start` to `goal` over the tile map using A* with
/// 4-directional moves and the Manhattan distance heuristic.
///
/// - Step cost is 1, plus `DOOR_EXTRA_COST` when entering a closed `Door`.
/// - The path **excludes** `start` and **includes** `goal`.
/// - `start == goal` returns `Some(vec![])`.
/// - A goal tile that cannot be entered, a goal walled off, or more than
///   `MAX_SEARCH_NODES` tiles expanded returns `None`.
pub fn find_path(map: &TileMap, start: (u16, u16), goal: (u16, u16)) -> Option<Vec<(u16, u16)>> {
    if start == goal {
        return Some(vec![]);
    }
    if !crew_can_enter(map, goal.0, goal.1) {
        return None;
    }

    let width = map.width();
    let height = map.height();
    let size = usize::from(width) * usize::from(height);
    let idx = |(x, y): (u16, u16)| usize::from(y) * usize::from(width) + usize::from(x);

    let mut g_score: Vec<Option<u32>> = vec![None; size];
    let mut came_from: Vec<Option<(u16, u16)>> = vec![None; size];
    let mut closed: Vec<bool> = vec![false; size];
    g_score[idx(start)] = Some(0);

    let mut counter: u64 = 0;
    // Ordered by (f, h, y, x, counter), smallest first.
    let mut open: BinaryHeap<SearchNode> = BinaryHeap::new();
    let start_h = manhattan(start, goal);
    open.push(SearchNode {
        f: start_h,
        h: start_h,
        y: start.1,
        x: start.0,
        counter,
    });
    counter += 1;

    let mut expanded: usize = 0;

    while let Some(SearchNode { y, x, .. }) = open.pop() {
        let current = (x, y);
        if closed[idx(current)] {
            continue;
        }
        expanded += 1;
        if expanded > MAX_SEARCH_NODES {
            return None;
        }
        closed[idx(current)] = true;

        if current == goal {
            return Some(reconstruct_path(&came_from, width, start, goal));
        }

        let current_g = g_score[idx(current)].unwrap_or(u32::MAX);

        for (dx, dy) in NEIGHBORS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                continue;
            }
            let nx = nx as u16;
            let ny = ny as u16;
            if !crew_can_enter(map, nx, ny) {
                continue;
            }

            let step_cost = 1 + door_enter_cost(map, nx, ny);
            let tentative_g = current_g + step_cost;
            let n_idx = idx((nx, ny));
            if tentative_g >= g_score[n_idx].unwrap_or(u32::MAX) {
                continue;
            }
            g_score[n_idx] = Some(tentative_g);
            came_from[n_idx] = Some(current);
            let h = manhattan((nx, ny), goal);
            open.push(SearchNode {
                f: tentative_g + h,
                h,
                y: ny,
                x: nx,
                counter,
            });
            counter += 1;
        }
    }

    None
}

fn reconstruct_path(
    came_from: &[Option<(u16, u16)>],
    width: u16,
    start: (u16, u16),
    goal: (u16, u16),
) -> Vec<(u16, u16)> {
    let idx = |(x, y): (u16, u16)| usize::from(y) * usize::from(width) + usize::from(x);
    let mut path = Vec::new();
    let mut cur = goal;
    while cur != start {
        path.push(cur);
        cur = came_from[idx(cur)].expect("came_from entry for path reconstruction");
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_10x10() -> TileMap {
        TileMap::filled(10, 10, TileKind::Floor)
    }

    #[test]
    fn path_10x10_room_length_14() {
        let map = empty_10x10();
        let path = find_path(&map, (1, 1), (8, 8)).expect("path should exist");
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
        assert_eq!(find_path(&map, (5, 5), (5, 5)), Some(vec![]));
    }

    #[test]
    fn goal_inside_wall_returns_none() {
        let mut map = empty_10x10();
        let _ = map.set_tile(5, 5, TileKind::Wall);
        assert_eq!(find_path(&map, (1, 1), (5, 5)), None);
    }

    #[test]
    fn goal_walled_off_returns_none() {
        let mut map = empty_10x10();
        // Surround (5,5) with walls so it cannot be entered.
        for (x, y) in [(4, 5), (6, 5), (5, 4), (5, 6)] {
            let _ = map.set_tile(x, y, TileKind::Wall);
        }
        assert_eq!(find_path(&map, (1, 1), (5, 5)), None);
    }

    #[test]
    fn determinism_pinned_path() {
        let map = empty_10x10();
        let mut paths = Vec::new();
        for _ in 0..100 {
            paths.push(find_path(&map, (1, 1), (5, 5)));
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
        let result = find_path(&map, (0, 0), (92, 92));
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

        let path_closed = find_path(&map, start, goal).expect("path should exist");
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
        let path_open = find_path(&map, start, goal).expect("path should exist");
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
        let path = find_path(&map, (90, 90), (103, 100)).expect("path into SE room should exist");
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
        assert_eq!(find_path(&map, (90, 90), (117, 90)), None);
    }

    #[test]
    fn space_tile_blocks_pathfinding() {
        // A 5-wide corridor of Floor with a 1-wide Space gap at x=2.
        let mut map = TileMap::filled(5, 1, TileKind::Floor);
        let _ = map.set_tile(2, 0, TileKind::Space);
        // No path across the Space gap.
        assert_eq!(find_path(&map, (0, 0), (4, 0)), None);
        // But each side is reachable from its own side.
        assert_eq!(find_path(&map, (0, 0), (1, 0)), Some(vec![(1, 0)]));
        assert_eq!(find_path(&map, (3, 0), (4, 0)), Some(vec![(4, 0)]));
    }

    #[test]
    fn path_goes_around_space_tile() {
        // A 3x3 Floor block with Space in the center; path from one corner
        // to the opposite corner must go around the Space tile.
        let mut map = TileMap::filled(3, 3, TileKind::Floor);
        let _ = map.set_tile(1, 1, TileKind::Space);
        let path = find_path(&map, (0, 0), (2, 2)).expect("path should exist around Space");
        assert!(
            !path.contains(&(1, 1)),
            "path must not cross the Space tile"
        );
        assert_eq!(path.last(), Some(&(2, 2)));
    }
}
