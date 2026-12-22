//! Blueprints on a level, for viewports to draw as ghosts
//! ([`crate::game::blueprint`]).

use crate::game::blueprint::{missing_materials, Blueprint};
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::engine::GameEngine;
use crate::game::grid::GridId;
use crate::game::heading::Heading;
use crate::game::read;
use crate::game::world::Position;

/// A blueprint: where it is, what it will do, what it still needs staged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlueprintView {
    pub at: Position,
    pub action: SiteAction,
    /// The way what it builds will face, if it has a front.
    pub facing: Option<Heading>,
    /// `(item kind, count)` still missing; empty when it can become a site.
    pub missing: Vec<(u16, u16)>,
    /// Planned by the game (a repair or rebuild after a hit), not the
    /// player.
    pub auto: bool,
}

impl GameEngine {
    /// The way what `action` builds at `at` will face, as far as its
    /// `turned` heading and the tile say.
    fn facing_of(
        &self,
        at: Position,
        action: SiteAction,
        turned: Option<&Heading>,
    ) -> Option<Heading> {
        let map = &self.grids().get(at.grid)?.level(at.z)?.tile_map;
        crate::game::facing::planned_facing(self.defs(), map, at.xy(), action, turned.copied())
    }

    /// The way what the construction site at `at` builds will face, if it
    /// has a front.
    pub fn site_facing(&self, at: Position) -> Option<Heading> {
        read::with::<ConstructionSite>(&self.ecs)
            .find(|(e, _)| e.get::<Position>() == Some(&at))
            .and_then(|(e, site)| self.facing_of(at, site.action, e.get::<Heading>()))
    }

    /// The blueprints on level `z` of `grid`, by tile (row, then column).
    pub fn blueprints_on(&self, grid: GridId, z: i16) -> Vec<BlueprintView> {
        let mut out: Vec<BlueprintView> = read::with::<Blueprint>(&self.ecs)
            .filter_map(|(e, blueprint)| {
                let at = *e.get::<Position>()?;
                ((at.grid, at.z) == (grid, z)).then(|| BlueprintView {
                    at,
                    action: blueprint.action,
                    facing: self.facing_of(at, blueprint.action, e.get::<Heading>()),
                    missing: missing_materials(&self.ecs, e.id()),
                    auto: blueprint.auto,
                })
            })
            .collect();
        out.sort_by_key(|b| (b.at.y, b.at.x));
        out
    }
}
