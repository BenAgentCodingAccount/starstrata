//! [`Dab`]s as quads, for both renderers.

use super::{ImageKey, Pose, Quad, Space};
use crate::game::world::Heading;
use crate::game::TRANSFORM_UNITS_PER_TILE;
use crate::render::snapshot::Dab;

/// Draw `dabs`, which lie in the tile space of a grid at `pose`.
pub fn push_dabs(dabs: &[Dab], pose: Pose, quads: &mut Vec<Quad>) {
    quads.extend(dabs.iter().map(|dab| dab_quad(dab, pose)));
}

fn dab_quad(dab: &Dab, pose: Pose) -> Quad {
    let tiles = |v: i64| (v as f64 / TRANSFORM_UNITS_PER_TILE as f64) as f32;
    let (w, h) = (tiles(dab.size.0) / 2.0, tiles(dab.size.1) / 2.0);
    let image = match dab.picture {
        Some(id) => ImageKey::Entity(id, Heading::S),
        None if dab.glow => ImageKey::Glow,
        None => ImageKey::White,
    };
    let mut quad = Quad::image(Space::World, [-w, -h, w, h], image);
    let (r, g, b, a) = dab.color;
    quad.mul = [r, g, b, a];
    let turn = Pose::turn(dab.angle);
    let (dx, dy) = pose.apply(tiles(dab.at.0), tiles(dab.at.1));
    quad.pose = Pose {
        cos: pose.cos * turn.cos - pose.sin * turn.sin,
        sin: pose.sin * turn.cos + pose.cos * turn.sin,
        dx,
        dy,
    };
    quad
}

#[cfg(test)]
mod tests {
    use super::*;

    const TILE: i64 = TRANSFORM_UNITS_PER_TILE;

    #[test]
    fn a_dab_is_placed_and_turned_with_its_grid() {
        let dab = Dab {
            at: (2 * TILE, 0),
            size: (TILE, TILE / 2),
            angle: 0x4000,
            picture: None,
            color: (1, 2, 3, 4),
            glow: true,
        };
        // A grid turned a quarter clockwise, one tile to the right.
        let pose = Pose {
            dx: 1.0,
            ..Pose::turn(0x4000)
        };
        let mut quads = Vec::new();
        push_dabs(&[dab], pose, &mut quads);
        let quad = quads[0];
        assert_eq!(quad.rect, [-0.5, -0.25, 0.5, 0.25]);
        assert_eq!((quad.pose.dx, quad.pose.dy), (1.0, 2.0));
        assert_eq!((quad.pose.cos, quad.pose.sin), (-1.0, 0.0), "a half turn");
        assert_eq!((quad.image, quad.mul), (ImageKey::Glow, [1, 2, 3, 4]));

        let hole = Dab {
            picture: Some(7),
            ..dab
        };
        push_dabs(&[hole], pose, &mut quads);
        assert_eq!(quads[1].image, ImageKey::Entity(7, Heading::S));
    }
}
