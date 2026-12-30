//! The paint on floor plates that shows (`paint.ron`), as pictures and
//! colours. Paint under a wall, a door or a window doesn't.

use super::SpriteId;
use crate::game::defs::Defs;
use crate::game::defs::RoomPart;
use crate::game::world::{Heading, TileMap};
use crate::render::sprite_registry::SpriteRegistry;

type Rgb = (u8, u8, u8);

/// The paint on one tile's floor plate, under what stands there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TilePaint {
    /// The tile.
    pub x: u16,
    /// The tile.
    pub y: u16,
    /// The whole plate's picture and colour, if it is painted.
    pub floor: Option<(SpriteId, Rgb)>,
    /// The marking's picture, how it is turned and its colour.
    pub marking: Option<(SpriteId, Heading, Rgb)>,
}

/// The paint that shows on `map`, by `(x, y)`.
pub(super) fn tile_paint(defs: &Defs, map: &TileMap) -> Vec<TilePaint> {
    let sprites = SpriteRegistry::new(defs);
    let shows = |x, y| {
        let kind = map.tile(x, y);
        kind.is_some_and(|kind| defs.tile(kind).room != RoomPart::Bound)
            || map.shape(x, y).is_some()
    };
    let painted = map.painted().iter().filter(|(&(x, y), _)| shows(x, y));
    painted
        .map(|(&(x, y), paint)| {
            let color = |id| defs.paint.color(id).map(|d| d.color);
            TilePaint {
                x,
                y,
                floor: paint
                    .floor
                    .and_then(color)
                    .map(|c| (sprites.painted_plate(), c)),
                marking: paint.marking.and_then(|m| {
                    Some((sprites.paint_pattern(m.pattern)?, m.turn, color(m.color)?))
                }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{Marking, Paint, TileKind};

    #[test]
    fn paint_shows_round_furniture_and_not_under_walls() {
        let defs = Defs::builtin();
        let (color, pattern) = (&defs.paint.colors[4], &defs.paint.patterns[1]);
        let paint = Paint {
            floor: None,
            marking: Some(Marking {
                pattern: pattern.id,
                turn: Heading::W,
                color: color.id,
            }),
        };
        let mut map = TileMap::new(4, 1);
        for x in 0..3 {
            map.set_paint(x, 0, paint).unwrap();
        }
        map.set_tile(1, 0, TileKind::Table).unwrap();
        map.set_tile(2, 0, TileKind::Wall).unwrap();
        let shown = tile_paint(defs, &map);
        assert_eq!(shown.iter().map(|p| p.x).collect::<Vec<_>>(), [0, 1]);
        let id = SpriteRegistry::new(defs).paint_pattern(pattern.id).unwrap();
        assert_eq!(shown[0].marking, Some((id, Heading::W, color.color)));
        assert_eq!(shown[0].floor, None);
    }
}
