//! What is laid over a tile's own picture: the colour of a material's
//! frame, a window's glass, the damage it has taken
//! (`docs/design/damage-and-materials.md`) and what grows in a tray.

use super::{Color, SpriteId};
use crate::game::defs::Defs;
use crate::game::farming::{Growth, Plant};
use crate::game::level::Level;
use crate::game::structure_damage::DamageStage;
use crate::game::world::{TileKind, TileMap};
use crate::render::sprite_registry::SpriteRegistry;

/// One picture over one tile, its colours multiplied by `color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileCoat {
    /// The tile.
    pub x: u16,
    /// The tile.
    pub y: u16,
    /// The picture; `None` for the tile's own again, in another colour.
    pub picture: Option<SpriteId>,
    /// For a picture that runs on to its neighbours: the sides it does so on
    /// (N = 1, E = 2, S = 4, W = 8), `picture` being the first of the 16 there
    /// are, in the order of their masks.
    pub goes_on: Option<u8>,
    /// Its colour, with its opacity.
    pub color: Color,
}

const PLAIN: (u8, u8, u8) = (255, 255, 255);

/// The colour of the metal the tile at `(x, y)` is built of.
fn metal_color(defs: &Defs, map: &TileMap, x: u16, y: u16) -> (u8, u8, u8) {
    let metal = map.made_top(x, y).map(|made| made.plating(defs).0);
    let metal = metal.filter(|&m| m != defs.crafting.building.plate);
    let metal = metal.and_then(|m| defs.crafting.material(m));
    metal.map_or(PLAIN, |m| m.color)
}

/// Both colours laid over each other.
fn times(a: (u8, u8, u8), b: (u8, u8, u8)) -> (u8, u8, u8) {
    let one = |a: u8, b: u8| (u16::from(a) * u16::from(b) / 255) as u8;
    (one(a.0, b.0), one(a.1, b.1), one(a.2, b.2))
}

/// Every coat on `map`, each tile's together and back to front: its frame,
/// its glass, its damage.
pub(super) fn tile_coats(defs: &Defs, map: &TileMap) -> Vec<TileCoat> {
    let sprites = SpriteRegistry::new(defs);
    // Which kinds have glass, looked up once rather than per tile.
    let glazed = TileKind::ALL.map(|kind| defs.tile(kind).glass.is_some());
    let width = usize::from(map.width());
    // Most tiles are plain and whole: the few that are not, marked, save
    // looking each tile up.
    let mut marked = vec![false; map.cells().0.len()];
    let made = map.all_made().keys().map(|&(x, y, _)| (x, y));
    let known = map.materials().keys().chain(map.damaged().keys());
    for (x, y) in known.copied().chain(made) {
        marked[usize::from(y) * width + usize::from(x)] = true;
    }
    let mut out = Vec::new();
    for (i, &kind) in map.cells().0.iter().enumerate() {
        if !marked[i] && !glazed[kind as usize] {
            continue;
        }
        let (x, y) = ((i % width) as u16, (i / width) as u16);
        let material = map.material(x, y).and_then(|id| defs.material(id));
        let metal = metal_color(defs, map, x, y);
        let plain = material.is_none() && metal == PLAIN;
        if plain && !glazed[kind as usize] && map.damage(x, y) == 0 {
            continue;
        }
        let mut push = |picture, (r, g, b): (u8, u8, u8), opacity| {
            let color = (r, g, b, opacity);
            out.push(TileCoat {
                x,
                y,
                picture,
                goes_on: None,
                color,
            });
        };
        let frame = times(material.map_or(PLAIN, |m| m.frame), metal);
        if frame != PLAIN {
            push(None, frame, 255);
        }
        let tile = defs.tile(kind);
        if let Some(glass) = material.and_then(|m| m.glass).or(tile.glass) {
            let picture = match kind {
                TileKind::BrokenWindow => sprites.jagged_glass(),
                _ => sprites.glass(),
            };
            push(Some(picture), glass.color, glass.opacity);
        }
        let stage = DamageStage::at(defs, map, x, y);
        if let Some(id) = stage.and_then(|s| sprites.damage(tile.damage_art, s)) {
            push(Some(id), PLAIN, 255);
        }
    }
    out
}

/// What grows in a tray and how far it is, by tile: all that changes how
/// trays look.
pub(super) type Growing = Vec<((u16, u16), u16, Growth)>;

/// What grows on `level`.
pub(super) fn growing(defs: &Defs, level: &Level) -> Growing {
    let trays = level.trays.iter();
    let plants = trays.filter_map(|(&at, tray)| Some((at, tray.plant.as_ref()?)));
    let stage = |(at, plant): ((u16, u16), &Plant)| {
        let crop = defs.crops.crop(plant.crop)?;
        let is_one = level.tile_map.tile(at.0, at.1) == Some(TileKind::Hydroponics);
        is_one.then(|| (at, plant.crop, plant.growth(crop)))
    };
    plants.filter_map(stage).collect()
}

/// The plants `growing`, over their trays.
pub(super) fn crop_coats(defs: &Defs, growing: &Growing) -> Vec<TileCoat> {
    let sprites = SpriteRegistry::new(defs);
    let coat = |&((x, y), crop, growth): &((u16, u16), u16, Growth)| TileCoat {
        x,
        y,
        picture: sprites.crop(crop, growth),
        goes_on: None,
        color: (255, 255, 255, 255),
    };
    growing.iter().map(coat).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::DamageArt;

    #[test]
    fn a_window_is_glazed_tinted_by_its_material_and_cracks() {
        let defs = Defs::builtin();
        let sprites = SpriteRegistry::new(defs);
        let mut map = TileMap::new(4, 1);
        map.set_tile(1, 0, TileKind::Window).unwrap();
        map.set_tile(2, 0, TileKind::Window).unwrap();
        let reinforced = defs.materials_for(TileKind::Window).next().unwrap();
        map.set_material(2, 0, Some(reinforced.id)).unwrap();
        map.set_damage(2, 0, reinforced.toughness.as_ref().unwrap().integrity / 2)
            .unwrap();
        let coats = tile_coats(defs, &map);
        let at = |x| -> Vec<_> { coats.iter().filter(|c| c.x == x).copied().collect() };
        assert!(at(0).is_empty(), "a whole floor has none");
        let plain = at(1);
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].picture, Some(sprites.glass()));
        let pictures: Vec<_> = at(2).iter().map(|c| c.picture).collect();
        let cracks = sprites.damage(DamageArt::Glass, DamageStage::Medium);
        assert_eq!(pictures, [None, Some(sprites.glass()), cracks]);
        assert_ne!(at(2)[1].color, plain[0].color, "its own glass");
    }

    #[test]
    fn a_broken_window_keeps_jagged_glass_of_its_colour() {
        let defs = Defs::builtin();
        let mut map = TileMap::filled(1, 1, TileKind::Window);
        let reinforced = defs.materials_for(TileKind::Window).next().unwrap();
        map.set_material(0, 0, Some(reinforced.id)).unwrap();
        map.wreck_tile(0, 0, TileKind::BrokenWindow).unwrap();
        let coats = tile_coats(defs, &map);
        assert_eq!(coats.len(), 2, "its frame and its glass");
        assert_eq!(coats[0].picture, None);
        let jagged = SpriteRegistry::new(defs).jagged_glass();
        assert_eq!(coats[1].picture, Some(jagged));
        let (r, g, b, _) = coats[1].color;
        assert_eq!((r, g, b), reinforced.glass.unwrap().color);
    }

    #[test]
    fn a_wall_has_the_colour_of_its_metal() {
        use crate::game::building::{Layer, MadeOf};
        let defs = Defs::builtin();
        let mut map = TileMap::filled(2, 1, TileKind::Wall);
        let copper = MadeOf::new(defs, &Default::default(), [(4, 148.into())]);
        map.set_made((1, 0, Layer::Top), copper).unwrap();
        let coats = tile_coats(defs, &map);
        let (r, g, b) = defs.crafting.material(148).unwrap().color;
        assert_eq!(coats.len(), 1);
        assert_eq!((coats[0].x, coats[0].picture), (1, None));
        assert_eq!(coats[0].color, (r, g, b, 255));
    }

    #[test]
    fn a_dented_wall_shows_it_and_a_whole_one_does_not() {
        let defs = Defs::builtin();
        let mut map = TileMap::filled(2, 1, TileKind::Wall);
        map.set_damage(1, 0, 500).unwrap();
        let coats = tile_coats(defs, &map);
        let heavy = SpriteRegistry::new(defs).damage(DamageArt::Structure, DamageStage::Heavy);
        assert_eq!(coats.len(), 1);
        assert_eq!((coats[0].x, coats[0].picture), (1, heavy));
    }
}
