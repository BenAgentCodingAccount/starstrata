//! The free camera's build mode, before the button is let go: a
//! see-through square on each tile it would plan, green where it can,
//! red where it can't, amber where something would be taken down or a
//! blueprint cancelled. Drawn among the marks of each tile's grid, like
//! the ghosts of planned blueprints (`snapshot/ghosts.rs`).

use crate::game::world::Position;
use crate::game::GameEngine;
use crate::render::shots::place::layer_of;
use crate::render::snapshot::ghosts::square;
use crate::render::snapshot::{Color, RenderSnapshot};

/// How a tile of the preview looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewTile {
    /// It can be planned there.
    Ok,
    /// It can't.
    Blocked,
    /// Something there would be taken down, or a blueprint cancelled.
    Remove,
}

impl PreviewTile {
    /// Its fill and its outline.
    pub fn colors(self) -> (Color, Color) {
        match self {
            Self::Ok => ((90, 230, 120, 70), (120, 255, 150, 190)),
            Self::Blocked => ((240, 70, 70, 70), (255, 100, 100, 190)),
            Self::Remove => ((255, 170, 60, 70), (255, 190, 90, 190)),
        }
    }
}

/// Draw `tiles`, each on its grid's layer if its level is in view.
pub fn push_build_preview(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    tiles: &[(Position, PreviewTile)],
) {
    for &(at, look) in tiles {
        let (fill, edge) = look.colors();
        if let Some((layer, _)) = layer_of(snapshot, engine, at) {
            layer.marks.extend(square(at.x, at.y, fill, edge));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::build_snapshot;

    #[test]
    fn each_tile_in_view_gets_a_square_of_its_look() {
        let engine = GameEngine::new_demo_scene();
        let at = engine.player_position().unwrap();
        let mut snapshot = build_snapshot(&engine);
        let before = snapshot.marks.len();
        let below = Position { z: at.z - 1, ..at };
        let tiles = [(at, PreviewTile::Ok), (below, PreviewTile::Blocked)];
        push_build_preview(&mut snapshot, &engine, &tiles);
        let added = &snapshot.marks[before..];
        assert_eq!(added.len(), 5, "one square, the other level is not in view");
        assert_eq!(added[0].color, PreviewTile::Ok.colors().0);
    }
}
