//! Planning blueprints from the free camera, between ticks: a line of one
//! build, a rectangle taken down a layer, a rectangle's blueprints and
//! sites cancelled ([`crate::game::blueprint::designate`]). The blueprints are
//! the player's (`auto` off), and cost nothing until crew bring materials.

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::blueprint::designate::{self, line_tiles, Plan};
use crate::game::blueprint::{choose, place_blueprint, place_turned, Blueprint};
use crate::game::construction::SiteAction;
use crate::game::fabricator::Pick;
use crate::game::grid::{GridId, Grids, TRANSFORM_UNITS_PER_TILE};
use crate::game::heading::Heading;
use crate::game::read;
use crate::game::storage::stockpile::{self, StockpileFilter};
use crate::game::world::{Position, TileState};

impl GameEngine {
    /// The tiles of a line of `action` from `from` towards `to`, each with
    /// what would be planned there, `turned` that way.
    pub fn plan_line(
        &self,
        from: Position,
        to: Position,
        action: SiteAction,
        turned: Option<Heading>,
    ) -> Vec<Plan> {
        line_tiles(from, to)
            .into_iter()
            .map(|at| designate::plan(&self.ecs, self.grids(), at, action, turned))
            .collect()
    }

    /// What the possessed person would build on the tile they face with
    /// `action` from its menu, `turned` that way: by itself its front is
    /// toward them, or away from the hull it hangs on.
    pub fn faced_plan(&self, action: SiteAction, turned: Option<Heading>) -> Option<Plan> {
        let here = self.player_position()?;
        let facing = self.player_facing()?;
        let (x, y) = here.faced(facing)?;
        let at = here.with_xy(x, y);
        let map = &self.grids().get(at.grid)?.level(at.z)?.tile_map;
        let hangs = crate::game::facing::hangs_at(self.defs(), map, (x, y), action);
        let turned = turned.or((!hangs).then(|| Heading::placed_by(facing)));
        let plan = designate::plan(&self.ecs, self.grids(), at, action, turned);
        // The menu offers only what can be done there.
        Some(Plan {
            action: Some(action),
            ..plan
        })
    }

    /// Plan `action` on every tile of the line from `from` towards `to`
    /// where it can be, each of `picks`: one for each thing it asks for
    /// ([`Defs::build_asks`]), or none for the usual. Returns how many were
    /// planned.
    ///
    /// [`Defs::build_asks`]: crate::game::defs::Defs::build_asks
    pub fn place_line(
        &mut self,
        from: Position,
        to: Position,
        action: SiteAction,
        turned: Option<Heading>,
        picks: &[Pick],
    ) -> usize {
        let plan = self.plan_line(from, to, action, turned);
        self.with_grids(|world, grids| {
            let mut planned = 0;
            for p in plan {
                let bp = p
                    .action
                    .and_then(|a| place_turned(world, grids, p.at, a, turned));
                if let Some(bp) = bp {
                    choose(world, bp, picks);
                    planned += 1;
                }
            }
            planned
        })
    }

    /// Have what is planned at `at` be of `picks` instead. Whether it is.
    pub fn choose_materials(&mut self, at: Position, picks: &[Pick]) -> bool {
        match self.plan_at(at) {
            Some((bp, _)) => choose(&mut self.ecs, bp, picks),
            None => false,
        }
    }

    /// The blueprint on the tile `at`.
    pub fn plan_at(&self, at: Position) -> Option<(Entity, &Blueprint)> {
        let mut all = read::with::<Blueprint>(&self.ecs);
        let (e, _) = all.find(|(e, _)| e.get::<Position>() == Some(&at))?;
        Some((e.id(), self.ecs.get(e.id())?))
    }

    /// What taking down the rectangle `a`..`b` would plan: the top layer
    /// there is, on each tile that has it.
    pub fn plan_deconstruct(&self, a: Position, b: Position) -> Vec<(Position, SiteAction)> {
        designate::deconstruct_plan(&self.ecs, self.grids(), a, b)
    }

    /// Take down the top layer in the rectangle `a`..`b`. Returns how many
    /// tiles were planned.
    pub fn deconstruct_rect(&mut self, a: Position, b: Position) -> usize {
        let plan = self.plan_deconstruct(a, b);
        self.with_grids(|world, grids| {
            plan.into_iter()
                .filter_map(|(at, action)| place_blueprint(world, grids, at, action, false))
                .count()
        })
    }

    /// Where the blueprints in the rectangle `a`..`b` are.
    pub fn blueprints_in(&self, a: Position, b: Position) -> Vec<Position> {
        designate::blueprints_in(&self.ecs, a, b)
            .into_iter()
            .map(|(_, at)| at)
            .collect()
    }

    /// Where the blueprints and construction sites in the rectangle
    /// `a`..`b` are: what [`Self::cancel_in`] would cancel.
    pub fn cancellable_in(&self, a: Position, b: Position) -> Vec<Position> {
        let sites = designate::sites_in(&self.ecs, a, b).into_iter();
        let mut all = self.blueprints_in(a, b);
        all.extend(sites.map(|(_, at)| at));
        all
    }

    /// Cancel the blueprints and construction sites in the rectangle
    /// `a`..`b` ([`designate::cancel_in`]): what was set aside for a
    /// blueprint is freed, what a site cost is put down. Returns how many.
    pub fn cancel_in(&mut self, a: Position, b: Position) -> usize {
        self.with_grids(|world, grids| designate::cancel_in(world, grids, a, b))
    }

    /// The tiles in the rectangle `a`..`b` that marking them a stockpile
    /// of `filter` would change, or with `None` the stockpile tiles there
    /// ([`stockpile::plan`]).
    pub fn plan_stockpile(
        &self,
        a: Position,
        b: Position,
        filter: Option<StockpileFilter>,
    ) -> Vec<Position> {
        stockpile::plan(&self.ecs, self.grids(), a, b, filter)
    }

    /// Mark the tiles in the rectangle `a`..`b` a stockpile of `filter`,
    /// or take the stockpiles there away with `None`. Returns how many
    /// tiles changed.
    pub fn mark_stockpile(
        &mut self,
        a: Position,
        b: Position,
        filter: Option<StockpileFilter>,
    ) -> usize {
        let tiles = self.plan_stockpile(a, b, filter);
        stockpile::mark(self.grids_mut(), &tiles, filter)
    }

    /// Whether the machine at `at` is switched on, for the free camera:
    /// `None` where there is nothing to switch or the grid is not the
    /// player's.
    pub fn switch_at(&self, at: Position) -> Option<bool> {
        let grid = self.grids().get(at.grid).filter(|g| g.owner.is_player())?;
        let map = &grid.level(at.z)?.tile_map;
        let kind = map.tile(at.x, at.y).filter(|k| k.is_switched());
        kind.map(|_| map.state(at.x, at.y) != Some(TileState::Machine { on: false }))
    }

    /// Switch the machine at `at` on or off, if [`Self::switch_at`] has one.
    pub fn switch_machine(&mut self, at: Position, on: bool) {
        if self.switch_at(at).is_none() {
            return;
        }
        let grid = self.grids_mut().get_mut(at.grid);
        if let Some(level) = grid.and_then(|g| g.level_mut(at.z)) {
            let state = TileState::Machine { on };
            let _ = level.tile_map.set_state(at.x, at.y, state);
        }
    }

    /// The stockpile tiles on level `z` of `grid` and what each takes, by
    /// `(y, x)`.
    pub fn stockpiles_on(&self, grid: GridId, z: i16) -> Vec<((u16, u16), StockpileFilter)> {
        let level = self.grids().get(grid).and_then(|g| g.level(z));
        let mut tiles: Vec<_> = level
            .map(|l| l.stockpiles.iter().map(|(&at, &f)| (at, f)).collect())
            .unwrap_or_default();
        tiles.sort_unstable_by_key(|&((x, y), _)| (y, x));
        tiles
    }

    /// The tile of level `z` of `grid` under point `(x, y)` of the view grid
    /// (in 1/65536 tiles), if that grid has that level and the point is on
    /// its tiles.
    pub fn tile_on_grid(&self, grid: GridId, z: i16, x: i64, y: i64) -> Option<Position> {
        let view = self.view_grid();
        let it = self.grids().get(grid)?;
        let map = &it.level(z)?.tile_map;
        let (gx, gy) = it.transform.relative_to(&view.transform).from_parent(x, y);
        let tile = |v: i64| u16::try_from(v.div_euclid(TRANSFORM_UNITS_PER_TILE)).ok();
        let (tx, ty) = (tile(gx)?, tile(gy)?);
        map.tile(tx, ty)?;
        Some(Position::new(grid, tx, ty, z))
    }

    /// Run `f` with the world and the grids apart.
    fn with_grids<R>(&mut self, f: impl FnOnce(&mut bevy_ecs::world::World, &Grids) -> R) -> R {
        let grids = std::mem::take(self.grids_mut());
        let out = f(&mut self.ecs, &grids);
        *self.grids_mut() = grids;
        out
    }
}
