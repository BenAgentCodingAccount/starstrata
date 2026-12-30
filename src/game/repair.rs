//! Repairing damaged tiles and wrecks
//! (`docs/design/damage-and-materials.md`, decision 10): a construction
//! site ([`crate::game::construction::SiteAction::Repair`]) that mends what
//! stands there, for part of what it was built from.

use serde::{Deserialize, Serialize};

use crate::game::building::Layer;
use crate::game::defs::{Defs, MaterialId};
use crate::game::structure_damage::DamageStage;
use crate::game::world::{TileKind, TileMap};

/// How bad it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Harm {
    /// Damaged, and still standing.
    Damaged(DamageStage),
    /// A wreck.
    Broken,
}

/// One repair: what is mended, as it was when the work was started. A site
/// keeps it, so cancelling gives back exactly what it cost, even after more
/// damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repair {
    /// The kind it is, or was before it broke.
    pub of: TileKind,
    /// Its material.
    pub material: Option<MaterialId>,
    /// How bad it was.
    pub harm: Harm,
}

impl Repair {
    /// The repair the tile at `(x, y)` needs; `None` when it is whole, or
    /// nothing anyone builds.
    pub fn needed_at(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Self> {
        let (of, harm) = match map.wreck(x, y) {
            Some(wreck) => (wreck.was, Harm::Broken),
            None => {
                let stage = DamageStage::at(defs, map, x, y)?;
                (map.tile(x, y)?, Harm::Damaged(stage))
            }
        };
        let repair = Self {
            of,
            material: map.material(x, y),
            harm,
        };
        (!repair.cost(defs).is_empty()).then_some(repair)
    }

    /// What it costs: for a wreck what the thing was built from, less the
    /// salvage still in it; for damage the stage's share of that
    /// (`repair.ron`), and at least one item.
    pub fn cost(&self, defs: &Defs) -> Vec<(u16, u16)> {
        let salvage = defs
            .toughness_of(self.of, self.material)
            .map_or(&[][..], |t| &t.salvage);
        let saved = |id: u16| salvage.iter().find(|s| s.0 == id).map_or(0, |s| s.1);
        let whole: Vec<(u16, u16)> = defs
            .tile_cost_of(self.of, self.material)
            .iter()
            .map(|&(id, n)| (id, n.saturating_sub(saved(id))))
            .filter(|&(_, n)| n > 0)
            .collect();
        let Harm::Damaged(stage) = self.harm else {
            return whole;
        };
        let pct = defs.repair.pct(stage);
        let share = |n: u16| ((u32::from(n) * pct + 50) / 100) as u16;
        let part: Vec<(u16, u16)> = whole
            .iter()
            .map(|&(id, n)| (id, share(n)))
            .filter(|&(_, n)| n > 0)
            .collect();
        if part.is_empty() {
            return whole.first().map(|&(id, _)| (id, 1)).into_iter().collect();
        }
        part
    }

    /// Mend the tile at `(x, y)`: a wreck is again what it was, facing as it
    /// did, in its shape and of its material; damage is gone. Nothing when something else
    /// stands there by now.
    pub fn finish(&self, map: &mut TileMap, x: u16, y: u16) -> Result<(), &'static str> {
        if let Some(wreck) = map.wreck(x, y).filter(|w| w.was == self.of) {
            let material = map.material(x, y);
            let made = map.made_top(x, y).cloned();
            let shape = map.shape(x, y);
            map.set_tile(x, y, wreck.was)?;
            map.set_shape(x, y, shape)?;
            map.set_made((x, y, Layer::Top), made.unwrap_or_default())?;
            map.set_heading(x, y, wreck.heading)?;
            return map.set_material(x, y, material);
        }
        if map.tile(x, y) == Some(self.of) {
            return map.set_damage(x, y, 0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::Heading;

    fn cost(of: TileKind, material: Option<MaterialId>, harm: Harm) -> Vec<(u16, u16)> {
        Repair { of, material, harm }.cost(Defs::builtin())
    }

    #[test]
    fn worse_damage_costs_more_up_to_nearly_a_rebuild() {
        let window = |harm| cost(TileKind::Window, None, harm);
        let strong = |harm| cost(TileKind::Window, Some(MaterialId(1)), harm);
        let [light, medium, heavy] = DamageStage::ALL.map(Harm::Damaged);
        assert_eq!(
            [light, medium, heavy, Harm::Broken].map(window),
            [vec![(4, 1)], vec![(4, 1)], vec![(4, 2)], vec![(4, 2)]]
        );
        assert_eq!(
            [light, medium, heavy, Harm::Broken].map(strong),
            [vec![(4, 1)], vec![(4, 2)], vec![(4, 2)], vec![(4, 3)]]
        );
        // A quarter of one part is still one.
        assert_eq!(cost(TileKind::Machine, None, light), vec![(6, 1)]);
    }

    /// Nothing is cheaper to take away and build again than to mend.
    #[test]
    fn mending_a_wreck_never_costs_more_than_replacing_it() {
        let defs = Defs::builtin();
        for def in defs.tiles.iter().filter(|d| d.wreck.is_some()) {
            let build = defs.tile_cost_of(def.kind, None);
            let salvage = &def.toughness.as_ref().unwrap().salvage;
            for (id, n) in cost(def.kind, None, Harm::Broken) {
                let has = |list: &[(u16, u16)]| list.iter().find(|i| i.0 == id).map_or(0, |i| i.1);
                assert!(n <= has(build) - has(salvage), "{:?}", def.kind);
            }
            assert!(!cost(def.kind, None, Harm::Broken).is_empty());
        }
    }

    #[test]
    fn a_wreck_is_again_what_it_was_and_damage_goes() {
        let defs = Defs::builtin();
        let mut map = TileMap::new(3, 1);
        map.set_tile(0, 0, TileKind::Recharger).unwrap();
        map.set_heading(0, 0, Heading::W).unwrap();
        map.wreck_tile(0, 0, TileKind::BrokenMachine).unwrap();
        let repair = Repair::needed_at(defs, &map, 0, 0).expect("broken");
        assert_eq!(
            (repair.of, repair.harm),
            (TileKind::Recharger, Harm::Broken)
        );
        repair.finish(&mut map, 0, 0).unwrap();
        assert_eq!(map.tile(0, 0), Some(TileKind::Recharger));
        assert_eq!(map.heading(0, 0), Heading::W);
        assert!(map.wrecks().is_empty());
        assert_eq!(Repair::needed_at(defs, &map, 0, 0), None, "whole");

        map.set_tile(1, 0, TileKind::Wall).unwrap();
        map.set_damage(1, 0, 1).unwrap();
        let repair = Repair::needed_at(defs, &map, 1, 0).expect("damaged");
        assert_eq!(repair.harm, Harm::Damaged(DamageStage::Light));
        // More damage while the work goes on is mended with the rest.
        map.set_damage(1, 0, 500).unwrap();
        repair.finish(&mut map, 1, 0).unwrap();
        assert_eq!(map.damage(1, 0), 0);
        // Something else by now: left alone.
        repair.finish(&mut map, 2, 0).unwrap();
        assert_eq!(map.tile(2, 0), Some(TileKind::Floor));
    }
}
