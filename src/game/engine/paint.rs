//! Painting floors from the build menu, between ticks: free and done at
//! once, since paint is only a look (`docs/design/floor-paint.md`).

use super::GameEngine;
use crate::game::blueprint::designate::rect_tiles;
use crate::game::defs::{PaintColorId, PaintPatternId};
use crate::game::heading::Heading;
use crate::game::world::{Marking, Paint, Position};

/// What painting a floor plate does to the paint on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brush {
    /// The whole plate this colour, under its marking.
    Floor(PaintColorId),
    /// This marking, over the plate's colour.
    Marking(PaintPatternId, PaintColorId),
    /// All paint off.
    Clean,
}

impl Brush {
    /// What a plate painted `was` is after it, a marking turned `turn`.
    pub fn over(self, was: Paint, turn: Heading) -> Paint {
        match self {
            Brush::Floor(color) => Paint {
                floor: Some(color),
                ..was
            },
            Brush::Marking(pattern, color) => Paint {
                marking: Some(Marking {
                    pattern,
                    turn,
                    color,
                }),
                ..was
            },
            Brush::Clean => Paint::default(),
        }
    }
}

impl GameEngine {
    /// The floor plates in the rectangle `a`..`b`, on the player's grids,
    /// that `brush` turned `turn` would change, and their paint after it.
    pub fn plan_paint(
        &self,
        a: Position,
        b: Position,
        brush: Brush,
        turn: Heading,
    ) -> Vec<(Position, Paint)> {
        let grid = self.grids().get(a.grid).filter(|g| g.owner.is_player());
        let Some(level) = grid.and_then(|g| g.level(a.z)) else {
            return Vec::new();
        };
        let map = &level.tile_map;
        // A pattern the same every way is always kept facing north, so
        // painting it again changes nothing.
        let turns = match brush {
            Brush::Marking(pattern, _) => self.defs().paint.pattern(pattern),
            _ => None,
        };
        let turn = turns.filter(|p| p.turns).map_or(Heading::N, |_| turn);
        rect_tiles(a, b)
            .into_iter()
            .filter(|at| map.takes_paint(at.x, at.y))
            .filter_map(|at| {
                let was = map.paint(at.x, at.y);
                let after = brush.over(was, turn);
                (after != was).then_some((at, after))
            })
            .collect()
    }

    /// Paint the rectangle `a`..`b` ([`Self::plan_paint`]). Returns how
    /// many plates changed.
    pub fn paint_rect(&mut self, a: Position, b: Position, brush: Brush, turn: Heading) -> usize {
        let plan = self.plan_paint(a, b, brush, turn);
        let grid = self.grids_mut().get_mut(a.grid);
        let Some(level) = grid.and_then(|g| g.level_mut(a.z)) else {
            return 0;
        };
        let painted = plan.into_iter().filter(|&(at, paint)| {
            let done = level.tile_map.set_paint(at.x, at.y, paint);
            done.is_ok()
        });
        painted.count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::{GridId, GridOwner};
    use crate::game::world::TileKind;

    const RED: PaintColorId = PaintColorId(5);
    const BLUE: PaintColorId = PaintColorId(12);
    const BORDER: PaintPatternId = PaintPatternId(1);
    const CHECKER: PaintPatternId = PaintPatternId(10);

    fn room() -> (GameEngine, Position, Position) {
        let mut engine = GameEngine::new_with_test_room();
        let map = engine.tile_map_mut();
        map.set_tile(4, 3, TileKind::Space).unwrap();
        (engine, Position::primary(3, 3), Position::primary(5, 3))
    }

    fn paint(engine: &GameEngine, at: Position) -> Paint {
        let level = engine.grids().get(at.grid).unwrap().level(at.z).unwrap();
        level.tile_map.paint(at.x, at.y)
    }

    #[test]
    fn a_colour_and_a_marking_keep_each_other_and_cleaning_takes_both() {
        let (mut engine, a, b) = room();
        assert_eq!(engine.paint_rect(a, b, Brush::Floor(RED), Heading::E), 2);
        let border = Brush::Marking(BORDER, BLUE);
        assert_eq!(engine.paint_rect(b, a, border, Heading::E), 2);
        let marking = Marking {
            pattern: BORDER,
            turn: Heading::E,
            color: BLUE,
        };
        let both = Paint {
            floor: Some(RED),
            marking: Some(marking),
        };
        assert_eq!((paint(&engine, a), paint(&engine, b)), (both, both));
        engine.paint_rect(a, a, Brush::Floor(BLUE), Heading::N);
        assert_eq!(paint(&engine, a).marking, Some(marking));
        assert_eq!(engine.paint_rect(a, b, Brush::Clean, Heading::N), 2);
        assert!(paint(&engine, a).is_plain() && paint(&engine, b).is_plain());
    }

    #[test]
    fn only_what_changes_is_painted() {
        let (mut engine, a, b) = room();
        let checker = Brush::Marking(CHECKER, RED);
        assert_eq!(engine.paint_rect(a, b, checker, Heading::S), 2);
        assert!(engine.plan_paint(a, b, checker, Heading::W).is_empty());
        let turned = Brush::Marking(BORDER, RED);
        engine.paint_rect(a, b, turned, Heading::S);
        assert_eq!(engine.plan_paint(a, b, turned, Heading::W).len(), 2);
    }

    #[test]
    fn somebody_elses_floor_is_left_alone() {
        let (mut engine, a, b) = room();
        let grid = engine.grids_mut().get_mut(GridId::PRIMARY).unwrap();
        grid.owner = GridOwner::Neutral;
        assert_eq!(engine.paint_rect(a, b, Brush::Floor(RED), Heading::N), 0);
    }
}
