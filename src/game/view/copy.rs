//! What to build to have another of what stands on a tile.

use crate::game::construction::SiteAction;
use crate::game::engine::GameEngine;
use crate::game::facing;
use crate::game::workplace::level_of;
use crate::game::world::{Heading, Position};

impl GameEngine {
    /// What builds the tile at `at`, and the way it faces if it has a
    /// front, in the shape it has; `None` for what nobody builds.
    pub fn build_of(&self, at: Position) -> Option<(SiteAction, Option<Heading>)> {
        let map = &level_of(self.grids(), at)?.tile_map;
        let kind = map.tile(at.x, at.y)?;
        let defs = self.defs();
        let action = match map.material(at.x, at.y) {
            Some(material) => SiteAction::BuildMaterial(material),
            None => {
                let mut all = defs.structures.iter();
                SiteAction::Build(all.find(|s| s.becomes == kind)?.structure)
            }
        };
        let action = action.in_shape(defs, map.shape(at.x, at.y));
        let turned = facing::turns(defs, action).then(|| map.heading(at.x, at.y));
        Some((action, turned))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::Structure;
    use crate::game::demo_scene::STATION_FABRICATOR;

    #[test]
    fn another_of_what_is_there_faces_the_same_way() {
        let engine = GameEngine::new_demo_scene();
        let of = |x, y| engine.build_of(Position::primary(x, y));
        let wall = SiteAction::Build(Structure::Wall);
        assert_eq!(of(64, 78), Some((wall, None)));
        // The hull's corner: another as slanted as it.
        let shape = engine.tile_map().shape(62, 78);
        assert!(shape.is_some());
        let corner = wall.in_shape(engine.defs(), shape);
        assert_eq!(of(62, 78), Some((corner, None)));
        assert_eq!(of(0, 0), None, "space");
        let (x, y) = STATION_FABRICATOR;
        let (action, turned) = of(x, y).unwrap();
        let defs = engine.defs();
        assert_eq!(action.label(defs), "Fabricator");
        let faces = engine.tile_map().heading(x, y);
        assert_eq!(turned, Some(faces));
    }
}
