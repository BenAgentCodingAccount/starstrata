//! What each sun, planet and moon looks like: which of the drawn kinds it
//! is and in what colours, from its `look`.

use crate::game::sector::{Body, BodyKind};
use crate::render::ui::shape::{Orb, Shape};
use crate::render::ui::theme::Rgba;
use crate::render::ui::Rect;

type Pair = (Rgba, Rgba);

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    (r, g, b, 255)
}

const SUN: Pair = (rgb(255, 196, 92), rgb(255, 140, 48));
const ROCKS: [Pair; 6] = [
    (rgb(44, 92, 140), rgb(120, 142, 92)),
    (rgb(166, 92, 58), rgb(108, 56, 44)),
    (rgb(182, 160, 122), rgb(128, 98, 74)),
    (rgb(58, 116, 128), rgb(196, 204, 204)),
    (rgb(92, 84, 92), rgb(178, 84, 44)),
    (rgb(150, 170, 186), rgb(94, 118, 150)),
];
const GASES: [Pair; 5] = [
    (rgb(198, 158, 114), rgb(236, 214, 178)),
    (rgb(76, 122, 178), rgb(150, 190, 218)),
    (rgb(172, 104, 74), rgb(224, 178, 136)),
    (rgb(92, 142, 146), rgb(178, 208, 196)),
    (rgb(128, 108, 158), rgb(196, 178, 206)),
];
const MOONS: [Pair; 4] = [
    (rgb(172, 172, 178), rgb(98, 98, 108)),
    (rgb(186, 168, 144), rgb(112, 94, 80)),
    (rgb(176, 190, 202), rgb(108, 126, 146)),
    (rgb(166, 138, 118), rgb(88, 72, 66)),
];

/// `body`, `far` pixels round `middle`, as much of it as is in `plot`,
/// lit from where `sun` is.
pub fn globe(body: &Body, plot: Rect, middle: (i32, i32), far: i32, sun: (i32, i32)) -> Shape {
    let look = usize::from(body.look);
    let (orb, (color, second)) = match body.kind {
        BodyKind::Sun | BodyKind::Belt => (Orb::Sun, SUN),
        BodyKind::Planet => (Orb::Rock, ROCKS[look % ROCKS.len()]),
        BodyKind::Giant => {
            let orb = if look / 8 % 2 == 0 {
                Orb::Ringed
            } else {
                Orb::Gas
            };
            (orb, GASES[look % GASES.len()])
        }
        BodyKind::Moon => (Orb::Moon, MOONS[look % MOONS.len()]),
    };
    let (dx, dy) = (sun.0 - body.coords.0, sun.1 - body.coords.1);
    let light = f64::from(dx).atan2(f64::from(-dy)).to_degrees() as i16;
    Shape::orb(
        plot,
        (middle, far),
        orb,
        light,
        (color, second, (look >> 8) as u8),
    )
}
