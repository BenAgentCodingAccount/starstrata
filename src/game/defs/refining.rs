//! What a refinery makes of each ore (`refining.ron`).

use serde::{Deserialize, Serialize};

use super::Defs;

/// One thing a refinery makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeDef {
    /// The item kind and how many of it a batch takes.
    pub input: (u16, u16),
    /// The item kind and how many of it a batch makes.
    pub output: (u16, u16),
    /// Ticks a batch takes at a plain pace.
    pub ticks: u32,
    /// Carbon dioxide let out each tick it runs.
    pub co2_per_tick: u32,
    /// Heat let out each tick it runs, as
    /// [`crate::game::atmosphere::Atmosphere::add_heat`] counts it.
    #[serde(default)]
    pub heat_per_tick: u32,
}

/// `refining.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefiningDef {
    /// The most ore a refinery is loaded with at a time.
    pub load: u16,
    /// The recipes, most wanted first.
    pub recipes: Vec<RecipeDef>,
}

impl RefiningDef {
    /// What is made of item kind `ore`, if anything.
    pub fn recipe(&self, ore: u16) -> Option<&RecipeDef> {
        self.recipes.iter().find(|r| r.input.0 == ore)
    }

    /// Of `count` of what `recipe` takes, how many go in: whole batches, no
    /// more than a load.
    pub fn takes(&self, recipe: &RecipeDef, count: u16) -> u16 {
        let count = count.min(self.load);
        count - count % recipe.input.1
    }
}

impl Defs {
    /// `refining.ron`: items there are, one recipe for an ore, batches that
    /// take time and fit a load, and nothing made of what it makes.
    pub(super) fn validate_refining(&self) -> Result<(), String> {
        let def = &self.refining;
        for r in &def.recipes {
            let known = [r.input, r.output]
                .iter()
                .all(|&(item, count)| self.item(item).is_some() && count > 0);
            let alone = def.recipes.iter().filter(|o| o.input.0 == r.input.0);
            if !known
                || r.ticks == 0
                || r.input.1 > def.load
                || alone.count() != 1
                || def.recipe(r.output.0).is_some()
            {
                return Err(format!(
                    "refining.ron: the recipe for item {} needs items there are, some \
                     time, a batch that fits the load, and no other recipe for it or \
                     for what it makes",
                    r.input.0
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(change: impl FnOnce(&mut RefiningDef)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        change(&mut defs.refining);
        defs.validate_refining()
    }

    #[test]
    fn recipes_must_make_sense() {
        assert_eq!(check(|_| {}), Ok(()));
        assert!(check(|d| d.recipes[0].ticks = 0).is_err());
        assert!(check(|d| d.recipes[0].output.0 = 9999).is_err());
        assert!(check(|d| d.recipes[0].input.1 = d.load + 1).is_err());
        assert!(check(|d| d.recipes[1].input = d.recipes[0].input).is_err());
        assert!(check(|d| d.recipes[1].output = d.recipes[0].input).is_err());
    }

    #[test]
    fn a_load_is_whole_batches() {
        let mut def = Defs::builtin().refining.clone();
        def.recipes[0].input.1 = 3;
        let recipe = def.recipes[0];
        assert_eq!(def.takes(&recipe, 2), 0);
        assert_eq!(def.takes(&recipe, 7), 6);
        assert_eq!(def.takes(&recipe, 99), 9);
    }
}
