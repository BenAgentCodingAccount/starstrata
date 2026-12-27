//! What fabricators and stoves make (`fabricator.ron`).

use serde::{Deserialize, Serialize};

use super::{Defs, Skill, MAX_SKILL};
use crate::game::world::TileKind;

/// A tab of the window: what kind of thing a recipe makes, and so which
/// machine makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FabTab {
    Parts,
    /// Components of circuits and beams, as good as what they are made of
    /// ([`crate::game::crafting`]).
    Circuits,
    /// Components that move and hold things, the same.
    Fittings,
    Ammo,
    /// Guns and cells made of components.
    Weapons,
    Dressings,
    Medicines,
    Suits,
    Tools,
    /// Cooked at a stove: the plain things.
    Basics,
    /// Cooked at a stove, and good for more than hunger.
    Meals,
}

impl FabTab {
    /// Every tab, in the order the window shows them.
    pub const ALL: [Self; 11] = [
        Self::Parts,
        Self::Circuits,
        Self::Fittings,
        Self::Ammo,
        Self::Weapons,
        Self::Dressings,
        Self::Medicines,
        Self::Suits,
        Self::Tools,
        Self::Basics,
        Self::Meals,
    ];

    /// The machine that makes what is under it.
    pub fn maker(self) -> TileKind {
        match self {
            Self::Basics | Self::Meals => TileKind::Stove,
            _ => TileKind::Fabricator,
        }
    }

    /// The tabs of the window of a machine of `kind`.
    pub fn of(kind: TileKind) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(move |t| t.maker() == kind)
    }
}

/// One thing a fabricator makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FabRecipeDef {
    /// Its own number: queues and saves name it by this.
    pub id: u16,
    pub name: String,
    /// The tab of the window it is under.
    pub tab: FabTab,
    /// The item kinds and how many of each one run takes.
    pub inputs: Vec<(u16, u16)>,
    /// The item kind and how many of it a run makes.
    pub output: (u16, u16),
    /// Ticks a run takes at a plain pace.
    pub work_ticks: u32,
    /// What the fabricator draws while this is what it makes.
    pub power_draw: u32,
    /// The skill it goes by, and the least level to work at it.
    pub min_skill: (Skill, u8),
    /// Experience in that skill for finishing a run.
    pub xp_reward: u32,
}

impl FabRecipeDef {
    /// The item kind what it makes is mostly made of, when that is what it
    /// goes by (`crafting.ron`); else `None`.
    pub fn material(&self, defs: &Defs) -> Option<u16> {
        let crafting = &defs.crafting;
        let gear = crafting.gear(self.output.0);
        let simple = gear.is_some_and(|g| g.body.is_none());
        if !simple && crafting.product(self.output.0).is_none() {
            return None;
        }
        super::main_input(self.inputs.iter().copied())
    }
}

/// `fabricator.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FabricatorDef {
    pub recipes: Vec<FabRecipeDef>,
}

impl FabricatorDef {
    /// The recipe numbered `id`.
    pub fn recipe(&self, id: u16) -> Option<&FabRecipeDef> {
        self.recipes.iter().find(|r| r.id == id)
    }
}

impl Defs {
    /// `fabricator.ron`: each recipe has a number and a name, takes items
    /// there are, each kind once and one crew can carry in one stack, and
    /// some time.
    pub(super) fn validate_fabricator(&self) -> Result<(), String> {
        let recipes = &self.fabricator.recipes;
        for r in recipes {
            let stack = |&(item, count): &(u16, u16)| {
                self.item(item)
                    .is_some_and(|i| count > 0 && count <= i.max_stack)
            };
            let once = |&(item, _): &(u16, u16)| {
                r.inputs.iter().filter(|other| other.0 == item).count() == 1
            };
            let fine = !r.name.is_empty()
                && !r.inputs.is_empty()
                && r.inputs.iter().all(|i| stack(i) && once(i))
                && self.item(r.output.0).is_some()
                && r.output.1 > 0
                && r.work_ticks > 0
                && r.min_skill.1 <= MAX_SKILL
                && recipes.iter().filter(|other| other.id == r.id).count() == 1;
            if !fine {
                return Err(format!(
                    "fabricator.ron: recipe {} needs a number of its own, a name, items \
                     there are (each kind once, at most a stack), some time and a level \
                     there is",
                    r.id
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(change: impl FnOnce(&mut Vec<FabRecipeDef>)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        change(&mut defs.fabricator.recipes);
        defs.validate_fabricator()
    }

    #[test]
    fn recipes_must_make_sense() {
        assert_eq!(check(|_| {}), Ok(()));
        assert!(check(|r| r[0].work_ticks = 0).is_err());
        assert!(check(|r| r[0].inputs.clear()).is_err());
        assert!(check(|r| r[0].inputs[0].1 = 21).is_err(), "over a stack");
        assert!(check(|r| r[0].inputs.push((148, 1))).is_err(), "twice");
        assert!(check(|r| r[0].output.0 = 9999).is_err());
        assert!(check(|r| r[0].min_skill.1 = MAX_SKILL + 1).is_err());
        assert!(check(|r| r[1].id = r[0].id).is_err());
    }
}
