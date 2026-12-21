//! Blueprints drawn as ghosts: a see-through blue square with an outline
//! on each blueprint's tile, among a layer's marks (under people and
//! things, as bright in the dark).

use super::dabs::Dab;
use super::Color;
use crate::game::grid::GridId;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};

/// The ghost's fill while it waits for materials.
pub const GHOST_FILL: Color = (90, 170, 255, 60);

/// Its outline.
pub const GHOST_EDGE: Color = (120, 190, 255, 170);

/// The outline's width.
const EDGE: i64 = TILE / 16;

/// The ghosts of the blueprints on level `z` of `grid`, in its frame.
pub(super) fn ghosts(engine: &GameEngine, grid: GridId, z: i16) -> Vec<Dab> {
    engine
        .blueprints_on(grid, z)
        .iter()
        .flat_map(|b| square(b.at.x, b.at.y, GHOST_FILL, GHOST_EDGE))
        .collect()
}

/// A see-through square on tile `(x, y)`, as bright in the dark: its
/// fill, then its four edges. Also the build mode's preview
/// (`render::build_preview`).
pub(crate) fn square(x: u16, y: u16, fill: Color, edge: Color) -> impl Iterator<Item = Dab> {
    let (cx, cy) = (
        i64::from(x) * TILE + TILE / 2,
        i64::from(y) * TILE + TILE / 2,
    );
    let half = TILE / 2 - EDGE / 2;
    let fill = dab((cx, cy), (TILE, TILE), fill);
    let edges = [
        ((cx, cy - half), (TILE, EDGE)),
        ((cx, cy + half), (TILE, EDGE)),
        ((cx - half, cy), (EDGE, TILE)),
        ((cx + half, cy), (EDGE, TILE)),
    ]
    .map(|(at, size)| dab(at, size, edge));
    std::iter::once(fill).chain(edges)
}

fn dab(at: (i64, i64), size: (i64, i64), color: Color) -> Dab {
    Dab {
        at,
        size,
        angle: 0,
        picture: None,
        color,
        glow: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::{SiteAction, Structure};
    use crate::game::world::Position;

    #[test]
    fn each_blueprint_is_a_filled_outlined_square_on_its_tile() {
        let mut engine = GameEngine::new_with_test_room();
        let grids = std::mem::take(engine.grids_mut());
        let at = Position::primary(3, 3);
        let action = SiteAction::Build(Structure::Lamp);
        crate::game::blueprint::place_blueprint(&mut engine.ecs, &grids, at, action, false)
            .unwrap();
        *engine.grids_mut() = grids;
        let marks = ghosts(&engine, GridId::PRIMARY, 0);
        assert_eq!(marks.len(), 5);
        assert_eq!(marks[0].at, (3 * TILE + TILE / 2, 3 * TILE + TILE / 2));
        assert_eq!(marks[0].size, (TILE, TILE));
        assert_eq!(marks[0].color, GHOST_FILL);
        assert!(marks[1..].iter().all(|d| d.color == GHOST_EDGE));
        assert!(
            ghosts(&engine, GridId::PRIMARY, 1).is_empty(),
            "another level"
        );
    }
}
