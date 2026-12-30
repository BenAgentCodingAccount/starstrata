//! Ore in rock: a picture of each grain for every set of sides a vein goes
//! on to, drawn in the ore's colour, and what glints in a rich one. Their
//! ids follow the coats'.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::defs::Grain;
use crate::game::heading::HeadingDef;
use crate::render::snapshot::SpriteId;

/// How the file of each side mask ends (N = 1, E = 2, S = 4, W = 8).
const SIDES: [&str; 16] = [
    "_none", "_n", "_e", "_ne", "_s", "_ns", "_es", "_nes", "_w", "_nw", "_ew", "_new", "_sw",
    "_nsw", "_esw", "_nesw",
];

const GLINT: &str = "tiles/veins/glint";

fn key(grain: Grain) -> &'static str {
    match grain {
        Grain::Nuggets => "tiles/veins/nuggets",
        Grain::Streaks => "tiles/veins/streaks",
        Grain::Crystals => "tiles/veins/crystals",
        Grain::Flakes => "tiles/veins/flakes",
    }
}

impl<'a> SpriteRegistry<'a> {
    pub(super) fn first_crop(&self) -> SpriteId {
        self.glint() + 1
    }

    /// The first of the 16 pictures of `grain`, one for each side mask in
    /// order.
    pub fn vein(&self, grain: Grain) -> SpriteId {
        self.first_vein() + (grain as usize * SIDES.len()) as SpriteId
    }

    /// What glints in a rich vein.
    pub fn glint(&self) -> SpriteId {
        self.first_vein() + (Grain::ALL.len() * SIDES.len()) as SpriteId
    }

    /// Push every entry, in id order.
    pub(super) fn push_vein_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let grains = Grain::ALL
            .into_iter()
            .flat_map(|g| SIDES.map(|sides| (key(g), sides)));
        out.extend(grains.chain([(GLINT, "")]).zip(self.first_vein()..).map(
            |((key, suffix), id)| SpriteEntry {
                id,
                key,
                suffix,
                shape: SpriteShape::OneTile,
                heading: HeadingDef::default(),
                fallback: None,
                label: None,
                ghost: false,
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn each_grain_has_a_picture_for_each_set_of_sides() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        let file = |id| {
            let entry = entries.iter().find(|e| e.id == id).unwrap();
            format!("{}{}", entry.key, entry.suffix)
        };
        assert_eq!(file(reg.vein(Grain::Nuggets)), "tiles/veins/nuggets_none");
        assert_eq!(file(reg.vein(Grain::Flakes) + 6), "tiles/veins/flakes_es");
        assert_eq!(file(reg.glint()), GLINT);
    }
}
