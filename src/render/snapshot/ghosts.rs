//! What is planned or being built, drawn as ghosts: the real thing's
//! picture, bluish grey and see-through, the way it will face, on its tile
//! (under people and things, as bright in the dark). A site's gets more
//! solid as the work goes on. What has no picture (taking something down,
//! mending it) is a see-through blue square.

use super::{ArtLook, Color, SpriteId};
use crate::game::construction::{SiteAction, SITE_WORK};
use crate::game::defs::Defs;
use crate::game::grid::GridId;
use crate::game::heading::Heading;
use crate::game::world::{Position, SubfloorKind, TileKind, TileShape};
use crate::game::GameEngine;
use crate::render::sprite_registry::{ShapedPart, SpriteRegistry};

/// The fill of a plan with no picture while it waits for materials.
pub const GHOST_FILL: Color = (90, 170, 255, 60);

/// A plan's outline.
pub const GHOST_EDGE: Color = (120, 190, 255, 170);

/// The mark on the side a plan faces.
const FRONT: Color = (190, 225, 255, 230);

/// Something not built yet, on a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ghost {
    /// The tile its picture is on; the bottom left one of a big thing's.
    pub at: (u16, u16),
    /// How many tiles it covers, right and up from `at`.
    pub size: (u8, u8),
    /// Its picture ([`SpriteRegistry::ghost`]), if it has one.
    pub picture: Option<SpriteId>,
    /// What the picture is multiplied by, with its opacity.
    pub color: Color,
    /// The way it faces, if it has a front.
    pub facing: Option<Heading>,
    /// The mark on the side it faces.
    pub front: Option<Color>,
    /// Over the whole tile, under the picture.
    pub fill: Option<Color>,
    pub edge: Option<Color>,
    /// What is laid under floors: drawn joined to its neighbours, planned
    /// and laid, in place of the picture.
    pub laid: Option<SubfloorKind>,
    /// The wall or window that fills only part of its tile it is drawn as,
    /// in place of the picture.
    pub shaped: Option<(ShapedPart, TileShape)>,
    /// The piece of an emblem or of some words it is, in place of the
    /// picture.
    pub art: Option<ArtLook>,
}

impl Ghost {
    /// `action` planned on the tile `at`, facing `facing`.
    pub fn planned(
        defs: &Defs,
        at: (u16, u16),
        action: SiteAction,
        facing: Option<Heading>,
    ) -> Self {
        let picture = SpriteRegistry::new(defs).ghost(action);
        // A fixture's picture is on the tile in front of its wall.
        let hung = match action {
            SiteAction::Mount { side, .. } => side.step(at.0, at.1).zip(Some(side)),
            _ => None,
        };
        let size = match action {
            SiteAction::BuildObject(kind) => crate::game::objects::size(defs, kind),
            _ => (1, 1),
        };
        let laid = match action {
            SiteAction::Lay(kind) => Some(kind),
            _ => None,
        };
        // A run reads as one line, with no box round each tile.
        let boxed = hung.is_none() && laid.is_none();
        Ghost {
            at: hung.map_or(at, |(front, _)| front),
            size,
            picture,
            color: (255, 255, 255, 235),
            facing: hung.map(|(_, side)| side).or(facing),
            front: facing.map(|_| FRONT),
            fill: (picture.is_none() || laid.is_some()).then_some(GHOST_FILL),
            edge: boxed.then_some(GHOST_EDGE),
            laid,
            shaped: action.shape().map(|shape| {
                let window = crate::game::facing::builds(defs, action) == Some(TileKind::Window);
                let part = if window {
                    ShapedPart::Window
                } else {
                    ShapedPart::Wall
                };
                (part, shape)
            }),
            art: None,
        }
    }

    /// The same being built, `progress` of the way to [`SITE_WORK`]. Its
    /// site's own overlay marks the tile. `None` when it has no picture.
    fn site(self, progress: u16) -> Option<Self> {
        self.picture?;
        let done = u32::from(progress.min(SITE_WORK)) * 135 / u32::from(SITE_WORK);
        Some(Ghost {
            color: (255, 255, 255, 120 + done as u8),
            fill: None,
            edge: None,
            ..self
        })
    }
}

/// The ghosts of the blueprints and sites on level `z` of `grid`.
pub(super) fn ghosts(engine: &GameEngine, grid: GridId, z: i16) -> Vec<Ghost> {
    let defs = engine.defs();
    let plans = engine.blueprints_on(grid, z).into_iter();
    let plans = plans.map(|b| Ghost::planned(defs, b.at.xy(), b.action, b.facing));
    let sites = engine.construction_sites_on(grid, z).into_iter();
    let sites = sites.filter_map(|(x, y, action, progress)| {
        let facing = engine.site_facing(Position::new(grid, x, y, z));
        Ghost::planned(defs, (x, y), action, facing).site(progress)
    });
    plans.chain(sites).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::Structure;

    /// The ghosts with `action` planned on (3, 3), turned east.
    fn planned(action: SiteAction) -> (GameEngine, Vec<Ghost>) {
        let mut engine = GameEngine::new_with_test_room();
        let at = Position::primary(3, 3);
        assert_eq!(engine.place_line(at, at, action, Some(Heading::E), &[]), 1);
        let all = ghosts(&engine, GridId::PRIMARY, 0);
        assert!(ghosts(&engine, GridId::PRIMARY, 1).is_empty());
        (engine, all)
    }

    #[test]
    fn a_blueprint_is_the_real_picture_the_way_it_was_turned() {
        let (engine, all) = planned(SiteAction::Build(Structure::Bunk));
        let reg = SpriteRegistry::new(engine.defs());
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].at, (3, 3));
        assert_eq!(all[0].facing, Some(Heading::E));
        assert_eq!(
            all[0].picture,
            reg.ghost(SiteAction::Build(Structure::Bunk))
        );
        assert!(all[0].front.is_some() && all[0].fill.is_none());
    }

    #[test]
    fn a_wall_has_no_front() {
        let (_, all) = planned(SiteAction::Build(Structure::Wall));
        assert_eq!((all[0].facing, all[0].front), (None, None));
        assert!(all[0].picture.is_some());
    }

    #[test]
    fn a_site_gets_more_solid_and_a_deconstruct_has_no_picture() {
        let defs = Defs::builtin();
        let bunk = Ghost::planned(defs, (1, 1), SiteAction::Build(Structure::Bunk), None);
        let alpha = |progress| bunk.site(progress).unwrap().color.3;
        assert!(alpha(0) < alpha(SITE_WORK / 2) && alpha(SITE_WORK) == 255);
        let down = Ghost::planned(defs, (1, 1), SiteAction::Deconstruct, None);
        assert_eq!(down.fill, Some(GHOST_FILL));
        assert_eq!(down.site(0), None);
    }
}
