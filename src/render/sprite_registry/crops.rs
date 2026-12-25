//! What grows in trays, laid over them: a seedling and a dead plant alike
//! for all, then each crop's half grown and ripe pictures, in file order.
//! Their ids follow the coats'.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::farming::Growth;
use crate::game::heading::HeadingDef;
use crate::render::snapshot::SpriteId;

const SPROUT: &str = "tiles/crops/sprout";
const DEAD: &str = "tiles/crops/dead";

impl<'a> SpriteRegistry<'a> {
    pub(super) fn first_ghost(&self) -> SpriteId {
        self.first_crop() + 2 + 2 * self.defs.crops.crops.len() as SpriteId
    }

    /// The picture of the crop kind `crop` as far as it is, if there is
    /// such a crop.
    pub fn crop(&self, crop: u16, growth: Growth) -> Option<SpriteId> {
        let place = self.defs.crops.crops.iter().position(|c| c.id == crop)?;
        Some(match growth {
            Growth::Sprout => self.first_crop(),
            Growth::Dead => self.first_crop() + 1,
            Growth::Young => self.first_crop() + 2 + 2 * place as SpriteId,
            Growth::Ripe => self.first_crop() + 3 + 2 * place as SpriteId,
        })
    }

    /// Push every crop's entry, in id order.
    pub(super) fn push_crop_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let crops = self.defs.crops.crops.iter();
        let own = crops.flat_map(|c| ["_young", "_ripe"].map(|stage| (c.sprite.as_str(), stage)));
        let all = [(SPROUT, ""), (DEAD, "")].into_iter().chain(own);
        out.extend(
            all.zip(self.first_crop()..)
                .map(|((key, suffix), id)| SpriteEntry {
                    id,
                    key,
                    suffix,
                    shape: SpriteShape::OneTile,
                    heading: HeadingDef::default(),
                    fallback: None,
                    label: None,
                    ghost: false,
                }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn each_crop_and_stage_has_its_own_picture() {
        let defs = Defs::builtin();
        let reg = SpriteRegistry::new(defs);
        let entries = reg.entries();
        for crop in &defs.crops.crops {
            for (growth, file) in [
                (Growth::Sprout, SPROUT.to_string()),
                (Growth::Dead, DEAD.to_string()),
                (Growth::Young, format!("{}_young", crop.sprite)),
                (Growth::Ripe, format!("{}_ripe", crop.sprite)),
            ] {
                let id = reg.crop(crop.id, growth).unwrap();
                let entry = entries.iter().find(|e| e.id == id).unwrap();
                assert_eq!(format!("{}{}", entry.key, entry.suffix), file);
            }
        }
    }
}
