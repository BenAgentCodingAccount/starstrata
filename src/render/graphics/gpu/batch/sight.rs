//! What the possessed person can't see ([`SightField`]), as black over the
//! world, for both renderers.

use super::{visible_tiles, Color, Pose, Quad, Space};
use crate::render::graphics::camera::Camera;
use crate::render::sight::SightField;

/// Cover the tiles of `field` that are hidden, and all the view outside it.
pub fn push_sight(field: &SightField, camera: &Camera, quads: &mut Vec<Quad>) {
    let (x0, y0, x1, y1) = visible_tiles(camera, Pose::IDENTITY);
    let mut cover = |x0: i32, y0: i32, x1: i32, y1: i32, a: u8| {
        if x0 < x1 && y0 < y1 && a > 0 {
            let rect = [x0 as f32, y0 as f32, x1 as f32, y1 as f32];
            let black = Color {
                r: 0,
                g: 0,
                b: 0,
                a,
            };
            quads.push(Quad::solid(Space::World, rect, black));
        }
    };
    let top = field.origin.1;
    let bottom = top + field.side;
    cover(x0, y0, x1, top.min(y1), 255);
    cover(x0, bottom.max(y0), x1, y1, 255);
    for y in top.max(y0)..bottom.min(y1) {
        // Runs of equally hidden tiles are one quad.
        let mut from = x0;
        for x in x0..x1 {
            let hidden = field.hidden_at(x, y);
            if x + 1 == x1 || field.hidden_at(x + 1, y) != hidden {
                cover(from, y, x + 1, y + 1, hidden);
                from = x + 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_hidden_is_covered_once_and_the_rest_left() {
        // Three tiles by three, the middle one in sight, the one right of
        // it half.
        let mut hidden = vec![255; 9];
        (hidden[4], hidden[5]) = (0, 100);
        let field = SightField {
            origin: (4, 4),
            side: 3,
            hidden,
        };
        let mut camera = Camera::new(320, 320);
        camera.set_zoom(16.0);
        camera.set_position(5.5, 5.5);
        let mut quads = Vec::new();
        push_sight(&field, &camera, &mut quads);
        let over = |x: f32, y: f32| -> Vec<u8> {
            let on = |q: &&Quad| {
                let [l, t, r, b] = q.rect;
                (l..r).contains(&x) && (t..b).contains(&y)
            };
            quads.iter().filter(on).map(|q| q.mul[3]).collect()
        };
        assert_eq!(over(5.5, 5.5), [0; 0]);
        assert_eq!(over(6.5, 5.5), [100]);
        for (x, y) in [(4.5, 4.5), (3.5, 5.5), (9.5, 5.5), (5.5, 0.5), (5.5, 9.5)] {
            assert_eq!(over(x, y), [255], "({x}, {y})");
        }
        assert!(quads.len() < 10, "in runs: {}", quads.len());
    }
}
