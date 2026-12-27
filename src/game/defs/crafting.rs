//! What materials are like and how what is made of them comes out
//! (`crafting.ron`, [`crate::game::crafting`]). Not `materials.ron`: that is
//! the makes of tiles.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Defs, RecipeSlot, Stat, MAX_SKILL, PLAIN};
use crate::game::crafting::grade::{FINEST, NORMAL};
use crate::game::world::TileKind;

/// What the weights of a formula add up to: one is a hundredth of a percent.
pub const WHOLE_WEIGHT: u32 = 10_000;

/// Something a material can have more or less of, from 0 to 100. Which of
/// them it has is up to its kind: a metal has other ones than a crop would.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Prop {
    /// How heavy it is for its size.
    Density,
    /// How well it stands up to blows and wear.
    Hardness,
    /// How well it carries current and heat.
    Conductivity,
    /// The heat a given mass of it soaks up.
    SpecificHeat,
    /// The heat it stands before it fails.
    MeltingPoint,
    /// How easily it is shaped.
    Malleability,
    /// The energy it holds.
    EnergyDensity,
    /// Density and specific heat together: worked out, never given.
    ThermalMass,
}

impl Prop {
    pub fn name(self) -> &'static str {
        match self {
            Self::Density => "Density",
            Self::Hardness => "Hardness",
            Self::Conductivity => "Conductivity",
            Self::SpecificHeat => "Specific heat",
            Self::MeltingPoint => "Melting point",
            Self::Malleability => "Malleability",
            Self::EnergyDensity => "Energy density",
            Self::ThermalMass => "Thermal mass",
        }
    }
}

/// What a material is like: what it has of what is said of its kind.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Props(pub BTreeMap<Prop, u8>);

impl Props {
    /// How much it has of `prop`, if that is said of it.
    pub fn get(&self, prop: Prop) -> Option<u8> {
        match prop {
            Prop::ThermalMass => {
                let of = |p| self.get(p).map(u32::from);
                let both = of(Prop::Density)? * of(Prop::SpecificHeat)?;
                Some(((both + 50) / 100) as u8)
            }
            _ => self.0.get(&prop).copied(),
        }
    }

    /// Whether none is over 100 or one that is worked out.
    pub fn is_valid(&self) -> bool {
        let fine = |(&p, &n): (&Prop, &u8)| n <= 100 && p != Prop::ThermalMass;
        !self.0.is_empty() && self.0.iter().all(fine)
    }
}

/// An item kind as a material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftMaterialDef {
    /// The kind (`items.ron` id).
    pub item: u16,
    /// What a thing made of it is called: "Steel" Chassis.
    pub name: String,
    pub props: Props,
    /// Whether it has to be made into something first: no slot takes it for
    /// its numbers. Default: no.
    #[serde(default)]
    pub raw: bool,
    /// Whether it comes in grades ([`crate::game::crafting::grade`]).
    /// Default: yes.
    #[serde(default = "yes")]
    pub graded: bool,
    /// The colour what is built of it is drawn in: the picture's own times
    /// this. Default: white, no change.
    #[serde(default = "white")]
    pub color: (u8, u8, u8),
}

fn white() -> (u8, u8, u8) {
    (255, 255, 255)
}

fn yes() -> bool {
    true
}

/// What a grade does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeDef {
    /// How good what is made of it comes out, in 1/1000 of a normal one's.
    pub lift: u32,
    /// What it is worth, in 1/1000 of a normal one.
    pub worth: u32,
}

/// What a formula counts.
/// What a formula can count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FormulaInput {
    /// What the material in the slot has of this.
    Has(Prop),
    /// How good the component in the slot is at this.
    Is(CraftStat),
}

impl FormulaInput {
    pub fn name(self) -> &'static str {
        match self {
            Self::Has(prop) => prop.name(),
            Self::Is(stat) => stat.name(),
        }
    }
}

/// One input of a formula and how much it counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaTerm {
    /// The name of the slot it is of. Default: the recipe's first.
    #[serde(default)]
    pub slot: String,
    pub of: FormulaInput,
    /// Out of [`WHOLE_WEIGHT`].
    pub weight: u32,
    /// Whether little of it is the better.
    #[serde(default)]
    pub less: bool,
}

/// What can be better or worse about something made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CraftStat {
    Integrity,
    HeatTolerance,
    Lightness,
    Capacity,
    Precision,
    Speed,
    Efficiency,
    ChargeRate,
    Sensitivity,
    Power,
    Focus,
}

impl CraftStat {
    pub fn name(self) -> &'static str {
        match self {
            Self::Integrity => "Integrity",
            Self::HeatTolerance => "Heat tolerance",
            Self::Lightness => "Lightness",
            Self::Capacity => "Capacity",
            Self::Precision => "Precision",
            Self::Speed => "Speed",
            Self::Efficiency => "Efficiency",
            Self::ChargeRate => "Charge rate",
            Self::Sensitivity => "Sensitivity",
            Self::Power => "Power",
            Self::Focus => "Focus",
        }
    }
}

/// How one stat comes about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatFormula {
    pub stat: CraftStat,
    pub from: Vec<FormulaTerm>,
}

/// An item kind that comes out as good as what it is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductDef {
    /// The kind (`items.ron` id).
    pub item: u16,
    pub stats: Vec<StatFormula>,
}

/// A gun, armour or cell that comes out as good as its parts and its maker
/// ([`crate::game::crafting::gear`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearDef {
    /// The kind (`items.ron` id).
    pub item: u16,
    /// How good it is itself.
    pub stats: Vec<StatFormula>,
    /// What that, and each component in it, does.
    pub effects: Vec<EffectDef>,
}

/// What parts can be fitted into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Host {
    /// A machine that is a tile of this kind.
    Tile(TileKind),
    /// An object of this decoration kind.
    Object(u16),
}

/// What how good a part is does for what it is in: a multiplier from `low`,
/// where the part has none of `from`, evenly up or down to `high`, where it
/// has all there is. Both in 1/1000. A plain part changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectDef {
    pub stat: Stat,
    /// The item kind of the part.
    pub part: u16,
    pub from: CraftStat,
    pub low: u32,
    pub high: u32,
}

impl EffectDef {
    /// The multiplier with `good` out of 1000 of what it goes by.
    pub fn at(&self, good: u16) -> u32 {
        let good = u64::from(good.min(1000));
        let sum = u64::from(self.low) * (1000 - good) + u64::from(self.high) * good;
        ((sum + 500) / 1000) as u32
    }
}

/// A machine that parts can be fitted into, one of each kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineDef {
    pub host: Host,
    /// The item kinds that go in, each a product.
    pub parts: Vec<u16>,
    pub effects: Vec<EffectDef>,
}

/// What `effects` come to, by stat in order, with parts that are as good as
/// `good` says; `None` there is a part that changes nothing. Leaves out what
/// is not changed.
pub fn combined(
    effects: &[EffectDef],
    good: impl Fn(&EffectDef) -> Option<u16>,
) -> BTreeMap<Stat, i64> {
    let mut all: BTreeMap<Stat, u32> = BTreeMap::new();
    for effect in effects {
        if let Some(good) = good(effect) {
            let so_far = all.entry(effect.stat).or_insert(PLAIN);
            *so_far = super::scaled(*so_far, effect.at(good));
        }
    }
    all.retain(|_, m| *m != PLAIN);
    all.into_iter().map(|(s, m)| (s, i64::from(m))).collect()
}

/// What building goes by where a cost names plating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingDef {
    /// The item kind that stands for it in a cost, and is used where nobody
    /// chose.
    pub plate: u16,
    /// What it is called.
    pub name: String,
    /// What a material has to be to do for it.
    pub takes: Vec<super::Bound>,
}

/// `crafting.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingDef {
    /// How much of the best a thing can be someone without any skill gets out
    /// of it, in 1/1000; one of the highest level gets it all.
    pub least_reach: u32,
    /// What each grade does, the worst first.
    pub grades: Vec<GradeDef>,
    pub materials: Vec<CraftMaterialDef>,
    pub building: BuildingDef,
    pub products: Vec<ProductDef>,
    pub gear: Vec<GearDef>,
    pub machines: Vec<MachineDef>,
}

impl CraftingDef {
    /// How good what is made of something of `grade` comes out, in 1/1000.
    pub fn lift(&self, grade: u8) -> u32 {
        self.grade(grade).map_or(PLAIN, |g| g.lift)
    }

    fn grade(&self, grade: u8) -> Option<&GradeDef> {
        self.grades.get(usize::from(grade).checked_sub(1)?)
    }

    /// What one worth `value` is worth at `grade`: at least 1 if it was.
    pub fn worth(&self, value: u32, grade: u8) -> u32 {
        let by = self.grade(grade).map_or(PLAIN, |g| g.worth);
        super::scaled(value, by).max(value.min(1))
    }

    /// How much of the best a thing can be a maker at `level` gets out of it,
    /// in 1/1000.
    pub fn reach(&self, level: u8) -> u32 {
        let more = (PLAIN - self.least_reach) * u32::from(level.min(MAX_SKILL));
        self.least_reach + more / u32::from(MAX_SKILL)
    }

    /// Item kind `item` as a material, if it is one.
    pub fn material(&self, item: u16) -> Option<&CraftMaterialDef> {
        self.materials.iter().find(|m| m.item == item)
    }

    /// How item kind `item` comes out, if that depends on what it is made of.
    pub fn product(&self, item: u16) -> Option<&ProductDef> {
        self.products.iter().find(|p| p.item == item)
    }

    /// How item kind `item` comes out, if it is a gun or gear that depends on
    /// its parts.
    pub fn gear(&self, item: u16) -> Option<&GearDef> {
        self.gear.iter().find(|g| g.item == item)
    }

    /// How each of the stats of item kind `item` comes about, if it has any.
    pub fn stats_of(&self, item: u16) -> &[StatFormula] {
        let gear = || self.gear(item).map(|g| &g.stats);
        let own = self.product(item).map(|p| &p.stats).or_else(gear);
        own.map_or(&[], |s| s)
    }

    /// What can be fitted into `host`, if anything.
    pub fn machine(&self, host: Host) -> Option<&MachineDef> {
        self.machines.iter().find(|m| m.host == host)
    }
}

impl Defs {
    /// The name of item kind `item` made mostly of `material`: "Steel
    /// Chassis".
    pub fn made_name(&self, item: u16, material: Option<u16>) -> String {
        let name = self.item_name(item);
        match material.and_then(|m| self.crafting.material(m)) {
            Some(material) => format!("{} {name}", material.name),
            None => name.to_string(),
        }
    }

    /// The materials item kind `item` can be named for: what goes into the
    /// first slot of its recipe. None for what is no component.
    pub fn component_materials(&self, item: u16) -> Vec<u16> {
        let recipe = self.fabricator.makes(item);
        match recipe.filter(|_| self.crafting.product(item).is_some()) {
            Some(recipe) => self.slot_kinds(&recipe.slots[0]),
            None => Vec::new(),
        }
    }

    /// `crafting.ron`: see its header.
    pub(super) fn validate_crafting(&self) -> Result<(), String> {
        let def = &self.crafting;
        if def.least_reach == 0 || def.least_reach > PLAIN {
            return Err("crafting.ron: least_reach goes from 1 to 1000".into());
        }
        let normal = def.grades.get(usize::from(NORMAL) - 1);
        let rising = |g: &[GradeDef]| g[0].lift < g[1].lift && g[0].worth < g[1].worth;
        let fine = def.grades.len() == usize::from(FINEST)
            && def.grades.windows(2).all(rising)
            && def.grades[0].lift > 0
            && normal.is_some_and(|g| (g.lift, g.worth) == (PLAIN, PLAIN));
        if !fine {
            return Err(format!(
                "crafting.ron: grades needs {FINEST}, each better than the one before, the \
                 {NORMAL}th of them 1000 and 1000"
            ));
        }
        let mut seen = BTreeSet::new();
        for m in &def.materials {
            let known = self.item(m.item).is_some() && seen.insert(m.item);
            if !known || m.name.is_empty() || !m.props.is_valid() {
                return Err(format!(
                    "crafting.ron: material {} needs an item of its own, a name and numbers \
                     up to 100",
                    m.item
                ));
            }
        }
        let plate = def.building.plate;
        if !self.is_plating(plate) || def.building.name.is_empty() {
            return Err("crafting.ron: building needs a name and a plate that does for it".into());
        }
        let mut seen = BTreeSet::new();
        for p in &def.products {
            let what = format!("crafting.ron: {}", self.item_name(p.item));
            if self.item(p.item).is_none() || !seen.insert(p.item) || p.stats.is_empty() {
                return Err(format!("{what} is unknown, given twice or has no stats"));
            }
            self.check_stats(p.item, &p.stats)
                .map_err(|why| format!("{what}: {why}"))?;
        }
        for g in &def.gear {
            let what = format!("crafting.ron: {}", self.item_name(g.item));
            if self.item(g.item).is_none() || !seen.insert(g.item) || g.effects.is_empty() {
                return Err(format!("{what} is unknown, given twice or has no effects"));
            }
            self.check_stats(g.item, &g.stats)
                .and_then(|()| self.check_effects(&g.effects))
                .and_then(|()| self.check_parts(g))
                .map_err(|why| format!("{what}: {why}"))?;
        }
        for (i, m) in def.machines.iter().enumerate() {
            let parts: BTreeSet<_> = m.parts.iter().collect();
            let known = match m.host {
                Host::Tile(_) => true,
                Host::Object(kind) => self.decoration(kind).is_some(),
            };
            let fine = known
                && def.machines[..i].iter().all(|other| other.host != m.host)
                && !m.parts.is_empty()
                && parts.len() == m.parts.len()
                && m.effects.iter().all(|e| parts.contains(&e.part));
            if !fine {
                return Err(format!(
                    "crafting.ron: machine {:?} is unknown, given twice, or has no parts, one \
                     twice or an effect of another",
                    m.host
                ));
            }
            self.check_effects(&m.effects)
                .map_err(|why| format!("crafting.ron: machine {:?}: {why}", m.host))?;
        }
        Ok(())
    }

    /// Whether each of `effects` goes by a stat its part has, and makes
    /// something.
    fn check_effects(&self, effects: &[EffectDef]) -> Result<(), String> {
        let bad = effects.iter().find(|e| {
            let stats = self.crafting.stats_of(e.part);
            let has = stats.iter().any(|s| s.stat == e.from);
            let sane = [e.low, e.high].iter().all(|m| (1..=10_000).contains(m));
            !has || !sane || !e.stat.is_multiplier()
        });
        match bad {
            Some(e) => Err(format!(
                "{:?} of {} needs a stat that has, a multiplier and numbers from 1 to 10000",
                e.stat,
                self.item_name(e.part)
            )),
            None => Ok(()),
        }
    }

    /// The recipe of `gear` takes every component its effects go by.
    fn check_parts(&self, gear: &GearDef) -> Result<(), String> {
        let slots = self
            .fabricator
            .makes(gear.item)
            .map_or(&[][..], |r| &r.slots);
        let takes = |part: u16| slots.iter().any(|s| s.exact() == Some(part));
        let others = gear.effects.iter().map(|e| e.part);
        match others.filter(|&p| p != gear.item).find(|&p| !takes(p)) {
            None => Ok(()),
            Some(p) => Err(format!("its recipe takes no {}", self.item_name(p))),
        }
    }

    /// One recipe makes item kind `item`, and each of `stats` is there once
    /// and comes about by what goes into its slots.
    fn check_stats(&self, item: u16, stats: &[StatFormula]) -> Result<(), String> {
        let makes = self.fabricator.recipes.iter();
        let makes: Vec<_> = makes.filter(|r| r.output.0 == item).collect();
        let [recipe] = makes[..] else {
            return Err("one recipe has to make it".into());
        };
        let kinds: BTreeSet<_> = stats.iter().map(|s| s.stat).collect();
        if kinds.len() != stats.len() {
            return Err("a stat is there twice".into());
        }
        let slot = |term: &FormulaTerm| {
            let named = |s: &&RecipeSlot| self.slot_name(s) == term.slot;
            match term.slot.is_empty() {
                true => recipe.slots.first(),
                false => recipe.slots.iter().find(named),
            }
        };
        for s in stats {
            check_formula(s, |term| {
                slot(term).is_some_and(|slot| match term.of {
                    FormulaInput::Is(stat) => {
                        let part = slot.exact().map(|item| self.crafting.stats_of(item));
                        part.is_some_and(|all| all.iter().any(|s| s.stat == stat))
                    }
                    FormulaInput::Has(prop) => self.slot_kinds(slot).iter().all(|&kind| {
                        let material = self.crafting.material(kind);
                        material.is_some_and(|m| m.props.get(prop).is_some())
                    }),
                })
            })
            .map_err(|why| format!("{:?}: {why}", s.stat))?;
        }
        Ok(())
    }
}

/// Whether `formula` is one: something counts, each thing `known` and once,
/// and all of it adds up.
fn check_formula(
    formula: &StatFormula,
    known: impl Fn(&FormulaTerm) -> bool,
) -> Result<(), &'static str> {
    let inputs: BTreeSet<_> = formula.from.iter().map(|t| (&t.slot, t.of)).collect();
    if inputs.len() != formula.from.len() {
        return Err("counts something twice");
    }
    if formula.from.iter().any(|t| t.weight == 0) {
        return Err("counts something for nothing");
    }
    let whole: u64 = formula.from.iter().map(|t| u64::from(t.weight)).sum();
    if whole != u64::from(WHOLE_WEIGHT) {
        return Err("its weights don't add up to 10000");
    }
    match formula.from.iter().all(known) {
        true => Ok(()),
        false => Err("counts what its slot does not have"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::Takes;
    use super::*;

    fn check(change: impl FnOnce(&mut Defs)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        change(&mut defs);
        defs.validate_crafting()
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        assert_eq!(check(|_| ()), Ok(()));
        assert!(check(|d| d.crafting.least_reach = 1001).is_err());
        assert!(check(|d| {
            d.crafting.materials[0].props.0.insert(Prop::Hardness, 101);
        })
        .is_err());
        assert!(check(|d| d.crafting.materials[0].item = 9999).is_err());
        assert!(
            check(|d| d.crafting.materials[1].item = 4).is_err(),
            "twice"
        );
        let first = |d: &mut Defs, f: fn(&mut StatFormula)| f(&mut d.crafting.products[0].stats[0]);
        assert!(check(|d| first(d, |s| s.from[0].weight += 1)).is_err());
        assert!(check(|d| first(d, |s| s.from.clear())).is_err());
        assert!(check(|d| first(d, |s| s.from[1] = s.from[0].clone())).is_err());
        assert!(check(|d| first(d, |s| s.from[0].slot = "Lid".into())).is_err());
        let precise = FormulaInput::Is(CraftStat::Precision);
        assert!(check(|d| d.crafting.products[0].stats[0].from[0].of = precise).is_err());
    }

    #[test]
    fn a_product_has_one_recipe_with_all_its_formulas_count() {
        let board = |d: &mut Defs, f: fn(&mut Vec<RecipeSlot>)| {
            let recipes = d.fabricator.recipes.iter_mut();
            let mut boards = recipes.filter(|r| r.output.0 == 140);
            f(&mut boards.next().unwrap().slots);
        };
        assert!(check(|d| board(d, |s| s[0].takes = Takes::Item(1))).is_err());
        assert!(check(|d| board(d, |s| s.truncate(1))).is_err());
        assert!(check(|d| d.fabricator.recipes.retain(|r| r.output.0 != 140)).is_err());
        assert!(check(|d| {
            let twice = d.fabricator.makes(140).unwrap().clone();
            d.fabricator.recipes.push(twice);
        })
        .is_err());
    }

    #[test]
    fn every_ore_and_material_in_stock_is_described() {
        let defs = Defs::builtin();
        let used = defs.refining.recipes.iter();
        for item in used.flat_map(|r| [r.input.0, r.output.0]) {
            let known = defs.crafting.material(item).is_some();
            assert!(known, "{}", defs.item_name(item));
        }
    }
}
