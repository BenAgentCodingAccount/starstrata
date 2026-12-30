//! Building walls and windows in a shape
//! ([`crate::game::world::TileShape`]): the plain build and the shape it is
//! to have, carried together by plans, sites, orders and saves. All but the
//! shape goes by the plain one: what it costs, where it goes, what it is
//! made of.

use serde::{Deserialize, Serialize};

use super::{SiteAction, Structure};
use crate::game::defs::{Defs, MaterialId};
use crate::game::world::{takes_shape, TileShape};

/// A build that can have a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shapeable {
    Structure(Structure),
    Material(MaterialId),
}

impl Shapeable {
    fn action(self) -> SiteAction {
        match self {
            Shapeable::Structure(s) => SiteAction::Build(s),
            Shapeable::Material(m) => SiteAction::BuildMaterial(m),
        }
    }
}

impl SiteAction {
    /// The same with no shape: a tile that fills its square.
    pub fn plain(self) -> SiteAction {
        match self {
            SiteAction::Shaped(of, _) => of.action(),
            other => other,
        }
    }

    /// The shape of what it builds, if it does not fill its tile.
    pub fn shape(self) -> Option<TileShape> {
        match self {
            SiteAction::Shaped(_, shape) => Some(shape),
            _ => None,
        }
    }

    /// The same in `shape`, or plain without one. What takes no shape
    /// ([`Self::takes_shape`]) is as it was.
    pub fn in_shape(self, defs: &Defs, shape: Option<TileShape>) -> SiteAction {
        let plain = self.plain();
        let Some(shape) = shape.filter(|_| plain.takes_shape(defs)) else {
            return plain;
        };
        match plain {
            SiteAction::Build(s) => SiteAction::Shaped(Shapeable::Structure(s), shape),
            SiteAction::BuildMaterial(m) => SiteAction::Shaped(Shapeable::Material(m), shape),
            other => other,
        }
    }

    /// Whether what it builds comes in shapes: walls and windows.
    pub fn takes_shape(self, defs: &Defs) -> bool {
        crate::game::facing::builds(defs, self).is_some_and(takes_shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::ShapeForm;

    #[test]
    fn only_walls_and_windows_come_in_shapes() {
        let defs = Defs::builtin();
        let slant = Some(TileShape::new(ShapeForm::Slant, 1, false));
        let wall = SiteAction::Build(Structure::Wall);
        let slanted = wall.in_shape(defs, slant);
        assert_eq!((slanted.shape(), slanted.plain()), (slant, wall));
        assert_eq!(slanted.in_shape(defs, None), wall);
        assert_eq!(slanted.cost(defs), wall.cost(defs));
        assert_eq!(slanted.label(defs), "Slanted Wall");
        let strong = SiteAction::BuildMaterial(MaterialId(1));
        assert_eq!(strong.in_shape(defs, slant).shape(), slant);
        let door = SiteAction::Build(Structure::Door);
        assert_eq!(door.in_shape(defs, slant), door);
    }
}
