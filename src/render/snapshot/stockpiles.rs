//! Stockpile tiles drawn as a faint tint of their kind's colour
//! (`stockpiles.ron`), among a layer's marks under the blueprints' ghosts.

use super::dabs::Dab;
use crate::game::grid::GridId;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};

/// How strong the tint is: faint, the floor shows through.
pub const TINT_ALPHA: u8 = 45;

/// The tints of the stockpile tiles on level `z` of `grid`, in its frame.
pub(super) fn tints(engine: &GameEngine, grid: GridId, z: i16) -> Vec<Dab> {
    engine
        .stockpiles_on(grid, z)
        .into_iter()
        .map(|((x, y), filter)| {
            let (r, g, b) = engine.defs().stockpile(filter).color;
            Dab {
                at: (
                    i64::from(x) * TILE + TILE / 2,
                    i64::from(y) * TILE + TILE / 2,
                ),
                size: (TILE, TILE),
                angle: 0,
                picture: None,
                color: (r, g, b, TINT_ALPHA),
                glow: true,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::StockpileFilter;
    use crate::game::world::Position;

    #[test]
    fn each_stockpile_tile_is_tinted_its_kind_s_colour() {
        let mut engine = GameEngine::new_with_test_room();
        let (a, b) = (Position::primary(2, 2), Position::primary(3, 2));
        engine.mark_stockpile(a, b, Some(StockpileFilter::Food));
        let tints = tints(&engine, GridId::PRIMARY, 0);
        assert_eq!(tints.len(), 2);
        let (r, g, bl) = engine.defs().stockpile(StockpileFilter::Food).color;
        assert_eq!(tints[0].color, (r, g, bl, TINT_ALPHA));
        assert_eq!(tints[0].at, (2 * TILE + TILE / 2, 2 * TILE + TILE / 2));
        assert_eq!(tints[1].at.0, 3 * TILE + TILE / 2);
    }
}
