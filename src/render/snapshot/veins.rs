//! The colours of rock: an asteroid's plain rock a little like the ore it
//! is mainly of, and each vein in its own colour and grain, running on into
//! its neighbours; a rich one darker, with glints.

use super::TileCoat;
use crate::game::defs::{Defs, VeinDef};
use crate::game::world::{Richness, TileKind, TileMap, Vein};
use crate::render::sprite_registry::SpriteRegistry;

type Rgb = (u8, u8, u8);

/// How much of the main ore's colour plain rock takes on, in percent.
const TINGE: u32 = 75;

/// How bright a vein is, by how rich, in percent, and how solid.
fn shade(rich: Richness) -> (u32, u8) {
    match rich {
        Richness::Poor => (100, 165),
        Richness::Normal => (100, 255),
        Richness::Rich => (74, 255),
    }
}

/// The colour rock mainly of `ore` is drawn in: that ore's hue, bright, so
/// that it tells and darkens nothing.
fn rock_color(ore: &VeinDef) -> Rgb {
    let (r, g, b) = ore.color;
    let most = u32::from(r.max(g).max(b).max(1));
    let one = |c: u8| (255 * (100 - TINGE) / 100 + u32::from(c) * 255 / most * TINGE / 100) as u8;
    (one(r), one(g), one(b))
}

/// The sides (N = 1, E = 2, S = 4, W = 8) on which the vein at `(x, y)` goes
/// on: into the same ore.
fn goes_on(map: &TileMap, x: u16, y: u16, vein: Vein) -> u8 {
    let same = |x: Option<u16>, y: Option<u16>| {
        let beside = x.zip(y).and_then(|(x, y)| map.vein(x, y));
        u8::from(beside.is_some_and(|v| v.ore == vein.ore))
    };
    same(Some(x), y.checked_sub(1))
        | same(x.checked_add(1), Some(y)) << 1
        | same(Some(x), y.checked_add(1)) << 2
        | same(x.checked_sub(1), Some(y)) << 3
}

/// Every coat on the rock of `map`, each tile's together and back to front.
pub(super) fn vein_coats(defs: &Defs, map: &TileMap) -> Vec<TileCoat> {
    let asteroids = &defs.sectors.asteroids;
    let main = map.veins().main.and_then(|ore| asteroids.vein(ore));
    let Some(main) = main.map(rock_color) else {
        return Vec::new();
    };
    let sprites = SpriteRegistry::new(defs);
    let width = usize::from(map.width());
    let mut out = Vec::new();
    for (i, &kind) in map.cells().0.iter().enumerate() {
        if !matches!(kind, TileKind::AsteroidRock | TileKind::OreVein) {
            continue;
        }
        let (x, y) = ((i % width) as u16, (i / width) as u16);
        let mut push = |picture, goes_on, (r, g, b): Rgb, opacity| {
            out.push(TileCoat {
                x,
                y,
                picture,
                goes_on,
                color: (r, g, b, opacity),
            });
        };
        push(None, None, main, 255);
        let vein = map.vein(x, y);
        let Some((vein, def)) = vein.and_then(|v| Some((v, asteroids.vein(v.ore)?))) else {
            continue;
        };
        let (bright, solid) = shade(vein.rich);
        let dim = |c: u8| (u32::from(c) * bright / 100) as u8;
        let color = (dim(def.color.0), dim(def.color.1), dim(def.color.2));
        let sides = goes_on(map, x, y, vein);
        push(Some(sprites.vein(def.grain)), Some(sides), color, solid);
        if vein.rich == Richness::Rich {
            push(Some(sprites.glint()), None, (255, 255, 255), 255);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vein_runs_on_into_its_own_ore_and_a_rich_one_is_darker_and_glints() {
        let defs = Defs::builtin();
        let mut map = TileMap::filled(4, 1, TileKind::AsteroidRock);
        assert!(vein_coats(defs, &map).is_empty(), "of nothing much");
        map.set_main_ore(Some(105));
        for (x, ore, rich) in [
            (1, 97, Richness::Normal),
            (2, 97, Richness::Rich),
            (3, 98, Richness::Rich),
        ] {
            map.set_vein(x, 0, Vein { ore, rich }).unwrap();
        }
        let coats = vein_coats(defs, &map);
        let at = |x| coats.iter().filter(move |c| c.x == x).collect::<Vec<_>>();
        assert_eq!((at(0).len(), at(0)[0].picture), (1, None));
        assert_eq!((at(1).len(), at(1)[1].goes_on), (2, Some(2)));
        assert_eq!((at(2).len(), at(2)[1].goes_on), (3, Some(8)));
        assert_eq!(at(3)[1].goes_on, Some(0), "another ore");
        assert_eq!(at(1)[1].picture, at(2)[1].picture);
        assert!(at(1)[1].color.0 > at(2)[1].color.0);
    }
}
