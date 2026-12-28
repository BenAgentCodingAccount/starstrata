//! [`Toward`]: how many steps many people each have to one place, by one
//! search back from it instead of one from each of them.

use std::collections::VecDeque;

use super::ground::{is_on, Ground};
use super::{crew_can_stand, MAX_SEARCH_NODES};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::world::Position;

/// What is known of the cheapest ways from a place to the goal.
#[derive(Clone, Copy)]
struct Ways {
    cost: u32,
    /// The fewest and the most steps among those of that cost.
    fewest: u32,
    most: u32,
    /// Nothing cheaper is to be found any more, nor another as cheap.
    settled: bool,
}

impl Default for Ways {
    fn default() -> Self {
        Self {
            cost: u32::MAX,
            fewest: 0,
            most: 0,
            settled: false,
        }
    }
}

/// What [`Toward::steps`] can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steps {
    /// [`super::find_path_across`] finds a way of this many steps.
    Many(usize),
    /// It finds none.
    NoWay,
    /// Ways equally cheap differ in length, or the search grew too big: ask
    /// it.
    Unsure,
}

/// The ways to one place for people inside, who don't go out into space. The
/// search goes only as far as the places it is asked about.
pub struct Toward<'a> {
    grids: &'a Grids,
    ground: Ground<'a, Ways>,
    /// The places reached, a list for each cost from `cost` on.
    open: VecDeque<Vec<Position>>,
    cost: u32,
    settled: usize,
    next: Vec<(Position, u32)>,
}

impl<'a> Toward<'a> {
    /// The ways to `goal`; `None` where nobody can stand.
    pub fn new(grids: &'a Grids, defs: &'a Defs, goal: Position) -> Option<Self> {
        let level = grids.get(goal.grid)?.level(goal.z)?;
        if !crew_can_stand(defs, level, goal.x, goal.y) {
            return None;
        }
        let mut ground: Ground<Ways> = Ground::new(grids, defs, goal, false);
        ground.stay_inside();
        ground.kept(goal).cost = 0;
        Some(Self {
            grids,
            ground,
            open: VecDeque::from([vec![goal]]),
            cost: 0,
            settled: 0,
            next: Vec::with_capacity(5),
        })
    }

    /// How many steps someone inside at `from` has.
    pub fn steps(&mut self, from: Position) -> Steps {
        if !is_on(self.grids, from) {
            return Steps::NoWay;
        }
        while !self.ground.kept(from).settled {
            if self.settled >= MAX_SEARCH_NODES {
                return Steps::Unsure;
            }
            if !self.settle_next() {
                return Steps::NoWay;
            }
        }
        let ways = *self.ground.kept(from);
        match ways.fewest == ways.most {
            true => Steps::Many(ways.fewest as usize),
            false => Steps::Unsure,
        }
    }

    /// Settle the nearest place not settled yet and reach those with a step
    /// to it. `false` once there is none.
    fn settle_next(&mut self) -> bool {
        let Some(front) = self.open.front_mut() else {
            return false;
        };
        let Some(p) = front.pop() else {
            self.open.pop_front();
            self.cost += 1;
            return true;
        };
        let ways = self.ground.kept(p);
        if std::mem::replace(&mut ways.settled, true) {
            return true;
        }
        let ways = *ways;
        self.settled += 1;
        self.next.clear();
        self.ground.steps_onto(p, &mut self.next);
        for &(n, step) in &self.next {
            let cost = self.cost + step;
            let known = self.ground.kept(n);
            if cost > known.cost {
                continue;
            }
            if cost == known.cost {
                known.fewest = known.fewest.min(ways.fewest + 1);
                known.most = known.most.max(ways.most + 1);
                continue;
            }
            *known = Ways {
                cost,
                fewest: ways.fewest + 1,
                most: ways.most + 1,
                settled: false,
            };
            while self.open.len() <= step as usize {
                self.open.push_back(Vec::new());
            }
            self.open[step as usize].push(n);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::pathfinding::find_path_across;
    use crate::game::spacewalk::is_outside;
    use crate::game::GameEngine;

    #[test]
    fn steps_are_those_of_a_search_from_each_place() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..30 {
            engine.tick();
        }
        let (grids, defs) = (engine.grids(), engine.defs());
        // From anywhere inside, walls and stairs too, over every grid and level.
        let mut all = Vec::new();
        for grid in grids.iter() {
            for (z, level) in grid.levels.iter() {
                let (w, h) = (level.tile_map.width(), level.tile_map.height());
                let tiles = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
                all.extend(tiles.map(|(x, y)| Position::new(grid.id, x, y, z)));
            }
        }
        all.retain(|&p| !is_outside(grids, p));
        let stands = |p: &&Position| {
            let level = grids.get(p.grid).and_then(|g| g.level(p.z)).unwrap();
            crew_can_stand(defs, level, p.x, p.y)
        };
        let goals: Vec<Position> = all.iter().filter(stands).copied().collect();
        let (mut many, mut none, mut up) = (0, 0, 0);
        for &goal in goals.iter().step_by(goals.len() / 25) {
            let mut toward = Toward::new(grids, defs, goal).unwrap();
            for &from in all.iter().step_by(all.len() / 150) {
                let path = find_path_across(grids, defs, from, goal);
                match toward.steps(from) {
                    Steps::Many(n) => {
                        assert_eq!(Some(n), path.map(|p| p.len()), "{from:?} to {goal:?}");
                        many += 1;
                        up += usize::from(from.z != goal.z);
                    }
                    Steps::NoWay => {
                        assert_eq!(path, None, "{from:?} to {goal:?}");
                        none += 1;
                    }
                    Steps::Unsure => {}
                }
            }
        }
        let mut toward = Toward::new(grids, defs, goals[0]).unwrap();
        let nowhere = Position::new(goals[0].grid, 0, 0, 99);
        assert_eq!(toward.steps(nowhere), Steps::NoWay);
        assert!(many > 200 && none > 20 && up > 5, "{many} {none} {up}");
    }
}
