//! Which way the possessed person goes to get to a place: where on their own
//! level the way leads, and what it does there. Follows the way they would
//! walk ([`crate::game::pathfinding`]), through docks and up ladders.

use crate::game::engine::GameEngine;
use crate::game::pathfinding::{crew_can_stand, find_nearest, MAX_SEARCH_NODES};
use crate::game::spacewalk::is_suited;
use crate::game::world::Position;

/// What the way to a place does where it leaves the level someone is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leads {
    /// It is on this level.
    There,
    /// Up or down a ladder or stairs, to this level.
    Climb { up: bool, level: i16 },
    /// Through a dock onto the grid of this name.
    Into(String),
    /// There is no way there on foot. The place, in words.
    Apart(String),
}

/// The way to the nearest of some places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WayView {
    /// The place itself.
    pub goal: Position,
    /// Where to go first, on the grid and level they are on; the goal itself
    /// when there is no way.
    pub toward: Position,
    pub leads: Leads,
    /// How many steps it is; `None` when there is no way.
    pub steps: Option<usize>,
}

/// Whether someone at `p` is at `goal`, or right beside it.
fn is_beside(goal: Position, p: Position) -> bool {
    let off = goal.x.abs_diff(p.x) + goal.y.abs_diff(p.y);
    (goal.grid, goal.z) == (p.grid, p.z) && off <= 1
}

impl GameEngine {
    /// The way from the possessed person to the nearest of `goals`: onto it,
    /// or beside what nobody can stand on. `None` with nobody possessed or
    /// nowhere to go.
    pub fn way_to(&self, goals: &[Position]) -> Option<WayView> {
        let who = self.player()?;
        let first = *goals.first()?;
        let (grids, defs) = (self.grids(), self.defs());
        let can_stand = |at: &Position| {
            let level = grids.get(at.grid).and_then(|g| g.level(at.z));
            level.is_some_and(|l| crew_can_stand(defs, l, at.x, at.y))
        };
        let goals: Vec<(Position, bool)> = goals.iter().map(|g| (*g, can_stand(g))).collect();
        let reached = |p: Position| {
            let mut all = goals.iter();
            all.find(|&&(g, onto)| if onto { g == p } else { is_beside(g, p) })
        };
        let path = self.player_position().and_then(|here| {
            let start = (here, is_suited(&self.ecs, who));
            let is_goal = |p| reached(p).is_some();
            let path = find_nearest(grids, defs, start, MAX_SEARCH_NODES, |_| false, is_goal)?;
            Some((here, path))
        });
        let Some((here, path)) = path else {
            return Some(WayView {
                goal: first,
                toward: first,
                leads: Leads::Apart(self.place_of(first)),
                steps: None,
            });
        };
        let end = path.last().copied().unwrap_or(here);
        let goal = reached(end).map_or(first, |g| g.0);
        let mut toward = here;
        let mut leads = Leads::There;
        for &step in &path {
            if step.grid != here.grid {
                let grid = grids.get(step.grid);
                leads = Leads::Into(grid.map_or(String::new(), |g| g.label()));
                break;
            }
            if step.z != here.z {
                leads = Leads::Climb {
                    up: step.z > here.z,
                    level: step.z,
                };
                break;
            }
            toward = step;
        }
        if leads == Leads::There {
            toward = goal;
        }
        Some(WayView {
            goal,
            toward,
            leads,
            steps: Some(path.len()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_levels::LADDER;
    use crate::game::grid::GridId;

    /// The demo's possessed person at `(x, y)` of its first level.
    fn stand(x: u16, y: u16) -> (GameEngine, Position) {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let at = Position::primary(x, y);
        engine.ecs.entity_mut(who).insert(at);
        (engine, at)
    }

    #[test]
    fn on_the_same_level_it_leads_to_the_nearest_place() {
        let (engine, at) = stand(LADDER.0, LADDER.1 + 1);
        let way = engine.way_to(&[at.with_xy(at.x, at.y + 40), at]).unwrap();
        assert_eq!((way.goal, way.steps), (at, Some(0)));
        assert_eq!(way.leads, Leads::There);
        assert!(engine.way_to(&[]).is_none());
    }

    #[test]
    fn another_level_leads_to_the_ladder_first() {
        let (mut engine, at) = stand(LADDER.0, LADDER.1 + 1);
        let below = Position::new(at.grid, LADDER.0, LADDER.1, at.z - 1);
        let way = engine.way_to(&[below]).unwrap();
        assert_eq!(way.toward, at.with_xy(LADDER.0, LADDER.1));
        let down = Leads::Climb {
            up: false,
            level: at.z - 1,
        };
        assert_eq!(way.leads, down);
        assert_eq!(way.goal, below);
        engine.release_player();
        assert!(engine.way_to(&[below]).is_none(), "nobody to lead");
    }

    #[test]
    fn a_docked_ship_leads_to_its_airlock_and_nothing_else_is_apart() {
        let (engine, at) = stand(LADDER.0, LADDER.1 + 1);
        let mut into = 0;
        for grid in engine.grids().iter().filter(|g| g.id != at.grid) {
            let docked = engine.grids().docks.root(grid.id) == engine.grids().docks.root(at.grid);
            let z = grid.levels.lowest();
            let map = &grid.level(z).unwrap().tile_map;
            let all = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
            let on = all.map(|(x, y)| Position::new(grid.id, x, y, z));
            let goals: Vec<Position> = on.collect();
            let way = engine.way_to(&goals).unwrap();
            match way.leads {
                Leads::Into(_) => {
                    assert!(docked && way.toward.grid == at.grid);
                    into += 1;
                }
                Leads::Apart(name) => assert!(!docked && !name.is_empty()),
                other => panic!("{other:?}"),
            }
        }
        assert!(into > 0);
        let gone = Position::new(GridId(9999), 1, 1, 0);
        let way = engine.way_to(&[gone]).unwrap();
        assert!(matches!(way.leads, Leads::Apart(_)));
    }
}
