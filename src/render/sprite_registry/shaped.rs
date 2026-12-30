//! Walls, windows and roofs that fill only part of their tile
//! ([`crate::game::world::TileShape`]): a picture of each part of one, of
//! every shape, for the sides to the north and south it runs on to. Half a
//! tile taller than their tile. Their ids follow the limbs'.

use std::sync::LazyLock;

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::heading::HeadingDef;
use crate::game::world::{ShapeForm, TileShape};
use crate::render::snapshot::SpriteId;

/// What of a shaped tile a picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapedPart {
    /// A wall.
    Wall,
    /// A window without its glass.
    Window,
    /// A broken window without what is left of its glass.
    BrokenWindow,
    /// A window's glass, drawn in its material's colour.
    Glass,
    /// What is left of a broken window's glass.
    JaggedGlass,
    /// The roof over a wall, from above.
    Roof,
    /// The roof over a window.
    RoofWindow,
    /// An asteroid's rock, which is only ever slanted.
    Rock,
}

impl ShapedPart {
    /// Every part, in id order.
    pub const ALL: [ShapedPart; 8] = [
        ShapedPart::Wall,
        ShapedPart::Window,
        ShapedPart::BrokenWindow,
        ShapedPart::Glass,
        ShapedPart::JaggedGlass,
        ShapedPart::Roof,
        ShapedPart::RoofWindow,
        ShapedPart::Rock,
    ];

    fn folder(self) -> &'static str {
        match self {
            ShapedPart::Wall => "wall",
            ShapedPart::Window => "window",
            ShapedPart::BrokenWindow => "window_broken",
            ShapedPart::Glass => "glass",
            ShapedPart::JaggedGlass => "broken_glass",
            ShapedPart::Roof => "roof",
            ShapedPart::RoofWindow => "roof_window",
            ShapedPart::Rock => "rock",
        }
    }

    /// Whether there is any of `shape`.
    pub fn comes_in(self, shape: TileShape) -> bool {
        self != ShapedPart::Rock || shape.form() == ShapeForm::Slant
    }

    /// Whether it has a front, which ends or runs on to the south and the
    /// north.
    fn has_ends(self) -> bool {
        !matches!(self, ShapedPart::Roof | ShapedPart::RoofWindow)
    }
}

/// How a picture's file ends for the sides it runs on to: north 1, south 2.
const ENDS: [&str; 4] = ["_none", "_n", "_s", "_ns"];

/// Pictures' numbers to a shape.
const EACH: usize = ENDS.len();

fn form_name(form: ShapeForm) -> &'static str {
    match form {
        ShapeForm::Slant => "slant",
        ShapeForm::Low => "low",
        ShapeForm::High => "high",
        ShapeForm::Round => "round",
        ShapeForm::Hollow => "hollow",
        ShapeForm::Notch => "notch",
    }
}

/// Each picture's key, by part and shape.
static KEYS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let of = |part: ShapedPart| {
        TileShape::all().map(move |shape| {
            let flipped = if shape.is_flipped() { "f" } else { "" };
            let (form, turn) = (form_name(shape.form()), shape.turn());
            format!("tiles/shaped/{}/{form}_{turn}{flipped}", part.folder())
        })
    };
    ShapedPart::ALL.into_iter().flat_map(of).collect()
});

/// `ends` of the sides `shape` has anything on.
fn with_side(shape: TileShape, ends: u8) -> u8 {
    let has = |side: usize| shape.side(side).0 != shape.side(side).1;
    ends & (u8::from(has(0)) | u8::from(has(2)) << 1)
}

/// Which pictures shaped tiles are drawn with, for a renderer to keep: it
/// knows no defs.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShapedPictures {
    first: SpriteId,
    glass: SpriteId,
    jagged_glass: SpriteId,
}

impl ShapedPictures {
    /// The part of a shaped tile that picture `id` is of a whole one.
    pub fn part_like(&self, id: SpriteId) -> Option<ShapedPart> {
        [
            (self.glass, ShapedPart::Glass),
            (self.jagged_glass, ShapedPart::JaggedGlass),
        ]
        .into_iter()
        .find_map(|(of, part)| (of == id).then_some(part))
    }

    /// The picture of `part` of a tile of `shape` that runs on to the
    /// north (1), the south (2) or both (3).
    pub fn picture(&self, part: ShapedPart, shape: TileShape, ends: u8) -> SpriteId {
        let ends = if part.has_ends() {
            with_side(shape, ends)
        } else {
            0
        };
        let at = (part as usize * TileShape::COUNT + shape.index()) * EACH;
        self.first + at as SpriteId + SpriteId::from(ends)
    }
}

impl<'a> SpriteRegistry<'a> {
    /// The pictures of shaped tiles.
    pub fn shaped(&self) -> ShapedPictures {
        ShapedPictures {
            first: self.first_shaped(),
            glass: self.glass(),
            jagged_glass: self.jagged_glass(),
        }
    }

    /// Push every picture there is, in id order.
    pub(super) fn push_shaped_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let shaped = self.shaped();
        for (part, keys) in ShapedPart::ALL
            .into_iter()
            .zip(KEYS.chunks(TileShape::COUNT))
        {
            let shapes = TileShape::all().zip(keys);
            for (shape, key) in shapes.filter(|(shape, _)| part.comes_in(*shape)) {
                for ends in 0..EACH as u8 {
                    let there = if part.has_ends() { ends } else { 0 };
                    if with_side(shape, ends) != ends || there != ends {
                        continue;
                    }
                    out.push(SpriteEntry {
                        id: shaped.picture(part, shape, ends),
                        key,
                        suffix: match part.has_ends() {
                            true => ENDS[usize::from(ends)],
                            false => "",
                        },
                        // One tile wide and one and a half tall.
                        shape: SpriteShape::Character,
                        heading: HeadingDef::default(),
                        fallback: None,
                        label: None,
                        ghost: false,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn every_shape_has_a_picture_of_each_part() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
        for part in ShapedPart::ALL {
            for shape in TileShape::all().filter(|&s| part.comes_in(s)) {
                for ends in 0..4 {
                    let id = reg.shaped().picture(part, shape, ends);
                    let mut found = entries.iter().filter(|e| e.id == id);
                    let file = found.next().expect("an entry").file();
                    assert!(found.next().is_none(), "{file} shares its id");
                    assert!(root.join(&file).is_file(), "no {file}");
                }
            }
        }
    }
}
