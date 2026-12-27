//! What is in the player's active hand, where it can be put down, and which
//! loose item a point is on.

use super::order_tile::TileItem;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::read;
use crate::game::spots::{self, Spot};
use crate::game::world::{Item, PersistId, PlayerCommand, Position};

/// How far from an item's middle, either way, a point is still on it, in
/// [`Spot`]'s units.
const REACH: f32 = 15.0;

impl GameEngine {
    /// What the player holds in the active hand.
    pub fn held(&self) -> Option<TileItem> {
        self.tile_item(carried::active_stack(&self.ecs, self.player()?)?)
    }

    /// The command that drops all of it at their feet.
    pub fn drop_held(&self) -> Option<PlayerCommand> {
        let item = self.held()?.id;
        let count = u16::MAX;
        Some(PlayerCommand::Drop { item, count })
    }

    /// Whether things can be put down on `at`.
    pub fn can_put_down_on(&self, at: Position) -> bool {
        spots::takes_things(self.defs(), self.grids(), at)
    }

    /// The loose item drawn at point `(x, y)` of the view grid, in tiles,
    /// on whichever grid has something there: of several, the one whose
    /// middle is nearest, the newest first.
    pub fn item_at_point(&self, (x, y): (f32, f32)) -> Option<u64> {
        let units = |v: f32| (f64::from(v) * TILE as f64) as i64;
        let on = self.tile_at_point(units(x), units(y))?;
        let grid = self.grids().get(on.grid)?.transform;
        let pose = grid.relative_to(&self.view_grid().transform);
        let (x, y) = pose.from_parent(units(x), units(y));
        // How far off an item's middle, in a spot's units.
        let off = |v: i64, spot: i8| {
            let from_middle = v.rem_euclid(TILE) - TILE / 2;
            (from_middle as f32 / TILE as f32 * f32::from(spots::PER_TILE) - f32::from(spot)).abs()
        };
        read::with::<Item>(&self.ecs)
            .filter_map(|(e, _)| {
                e.get::<Position>().filter(|&&at| at == on)?;
                let spot = e.get::<Spot>().copied().unwrap_or_default();
                let (dx, dy) = (off(x, spot.x), off(y, spot.y));
                let near = dx <= REACH && dy <= REACH;
                near.then_some((dx.hypot(dy), e.get::<PersistId>()?.0))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
            .map(|(_, id)| id)
    }
}
