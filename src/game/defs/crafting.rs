//! What materials are like and how what is made of them comes out
//! (`crafting.ron`, [`crate::game::crafting`]). Not `materials.ron`: that is
//! the makes of tiles.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Defs, Stat, PLAIN};
use crate::game::crafting::grade::{FINEST, NORMAL};
use crate::game::world::TileKind;

/// What the weights of a formula add up to: one is a hundredth of a percent.
pub const WHOLE_WEIGHT: u32 = 10_000;

/// What a material is like, each from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MaterialProps {
    /// How heavy it is for its size.
    pub density: u8,
    /// How well it stands up to blows and wear.
    pub hardness: u8,
    /// How well it carries current and heat.
    pub conductivity: u8,
    /// The heat a given mass of it soaks up.
    pub specific_heat: u8,
    /// The heat it stands before it fails.
    pub melting_point: u8,
    /// How easily it is shaped.
    pub malleability: u8,
    /// The energy it holds.
    pub energy_density: u8,
}

impl MaterialProps {
    /// Each with its name.
    pub fn named(&self) -> [(&'static str, u8); 7] {
        [
            (FormulaInput::Density.name(), self.density),
            (FormulaInput::Hardness.name(), self.hardness),
            (FormulaInput::Conductivity.name(), self.conductivity),
            (FormulaInput::SpecificHeat.name(), self.specific_heat),
            (FormulaInput::MeltingPoint.name(), self.melting_point),
            (FormulaInput::Malleability.name(), self.malleability),
            (FormulaInput::EnergyDensity.name(), self.energy_density),
        ]
    }

    /// Whether none is over 100.
    pub fn is_valid(&self) -> bool {
        self.named().iter().all(|&(_, n)| n <= 100)
    }
}

/// An item kind as a material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftMaterialDef {
    /// The kind (`items.ron` id).
    pub item: u16,
    /// What a thing made of it is called: "Steel" Chassis.
    pub name: String,
    pub props: MaterialProps,
    /// Whether it comes in grades ([`crate::game::crafting::grade`]).
    /// Default: yes.
    #[serde(default = "yes")]
    pub graded: bool,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FormulaInput {
    Density,
    Hardness,
    Conductivity,
    SpecificHeat,
    MeltingPoint,
    Malleability,
    EnergyDensity,
    /// Density and specific heat together.
    ThermalMass,
    /// The maker's level in the recipe's skill, as far as it shows.
    CraftSkill,
}

impl FormulaInput {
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
            Self::CraftSkill => "Craft skill",
        }
    }
}

/// One input of a formula and how much it counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaTerm {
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
    /// The component it is named for. Default: none, it is made of plain
    /// materials.
    #[serde(default)]
    pub body: Option<u16>,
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

/// `crafting.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingDef {
    /// How much of a maker's skill shows in a material that can't be
    /// shaped, in 1/1000.
    pub skill_floor: u32,
    /// What each grade does, the worst first.
    pub grades: Vec<GradeDef>,
    pub materials: Vec<CraftMaterialDef>,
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

/// Of the `(kind, count)`s something is made from, the kind there is the most
/// of: what it is said to be made of.
pub fn main_input(inputs: impl IntoIterator<Item = (u16, u16)>) -> Option<u16> {
    let most = inputs
        .into_iter()
        .max_by_key(|&(kind, count)| (count, std::cmp::Reverse(kind)));
    most.map(|(kind, _)| kind)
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

    /// What component `item` can be mostly made of, as its recipes go; none
    /// for what is no component.
    pub fn component_materials(&self, item: u16) -> Vec<u16> {
        if self.crafting.product(item).is_none() {
            return Vec::new();
        }
        let recipes = self.fabricator.recipes.iter();
        let its = recipes.filter(|r| r.output.0 == item);
        its.filter_map(|r| r.material(self)).collect()
    }

    /// `crafting.ron`: see its header.
    pub(super) fn validate_crafting(&self) -> Result<(), String> {
        let def = &self.crafting;
        if def.skill_floor > 1000 {
            return Err("crafting.ron: skill_floor is over 1000".into());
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
        let mut seen = BTreeSet::new();
        for p in &def.products {
            let what = format!("crafting.ron: {}", self.item_name(p.item));
            if self.item(p.item).is_none() || !seen.insert(p.item) || p.stats.is_empty() {
                return Err(format!("{what} is unknown, given twice or has no stats"));
            }
            check_stats(&p.stats)
                .and_then(|()| self.check_makes(p.item))
                .map_err(|why| format!("{what}: {why}"))?;
        }
        for g in &def.gear {
            let what = format!("crafting.ron: {}", self.item_name(g.item));
            if self.item(g.item).is_none() || !seen.insert(g.item) || g.effects.is_empty() {
                return Err(format!("{what} is unknown, given twice or has no effects"));
            }
            check_stats(&g.stats)
                .and_then(|()| self.check_effects(&g.effects))
                .and_then(|()| match g.body {
                    Some(body) => self.check_assembly(g, body),
                    None => self.check_makes(g.item),
                })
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

    /// `gear` made round a `body`: a recipe takes that and all its effects go
    /// by, all of them components.
    fn check_assembly(&self, gear: &GearDef, body: u16) -> Result<(), String> {
        let others = gear.effects.iter().map(|e| e.part);
        let needs: Vec<u16> = others.filter(|&p| p != gear.item).chain([body]).collect();
        let recipes = self.fabricator.recipes.iter();
        let mut recipes = recipes.filter(|r| r.output.0 == gear.item);
        let takes_all = recipes.any(|r| {
            let takes = |part: &u16| r.inputs.iter().any(|i| i.0 == *part);
            needs.iter().all(takes)
        });
        match takes_all && needs.iter().all(|&p| self.crafting.product(p).is_some()) {
            true => Ok(()),
            false => Err(format!("no recipe takes all of the components {needs:?}")),
        }
    }

    /// The recipes of product `item`: there is one, each only of materials,
    /// with more of one than of any other, and no two of the same one.
    fn check_makes(&self, item: u16) -> Result<(), String> {
        let recipes = self.fabricator.recipes.iter();
        let mut mains = BTreeSet::new();
        for r in recipes.filter(|r| r.output.0 == item) {
            if let Some((bad, _)) =
                (r.inputs.iter()).find(|i| self.crafting.material(i.0).is_none())
            {
                return Err(format!("{} takes {bad}, which is no material", r.name));
            }
            let most = r.inputs.iter().map(|i| i.1).max();
            let mains_here = r.inputs.iter().filter(|i| Some(i.1) == most).count();
            if mains_here != 1 || !mains.insert(main_input(r.inputs.iter().copied())) {
                return Err(format!(
                    "{} needs more of one material than of the others, and one no other \
                     recipe for it is mostly of",
                    r.name
                ));
            }
        }
        match mains.is_empty() {
            true => Err("nothing makes it".into()),
            false => Ok(()),
        }
    }
}

/// Whether each of `stats` is there once and comes about somehow.
fn check_stats(stats: &[StatFormula]) -> Result<(), String> {
    let kinds: BTreeSet<_> = stats.iter().map(|s| s.stat).collect();
    if kinds.len() != stats.len() {
        return Err("a stat is there twice".into());
    }
    for s in stats {
        check_formula(s).map_err(|why| format!("{:?}: {why}", s.stat))?;
    }
    Ok(())
}

/// Whether `formula` is one: something counts, each thing once, and all of it
/// adds up.
fn check_formula(formula: &StatFormula) -> Result<(), &'static str> {
    let inputs: BTreeSet<_> = formula.from.iter().map(|t| t.of).collect();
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
    let bad_skill = |t: &FormulaTerm| t.less && t.of == FormulaInput::CraftSkill;
    match formula.from.iter().any(bad_skill) {
        true => Err("is better for less skill"),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(change: impl FnOnce(&mut Defs)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        change(&mut defs);
        defs.validate_crafting()
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        assert_eq!(check(|_| ()), Ok(()));
        assert!(check(|d| d.crafting.skill_floor = 1001).is_err());
        assert!(check(|d| d.crafting.materials[0].props.hardness = 101).is_err());
        assert!(check(|d| d.crafting.materials[0].item = 9999).is_err());
        assert!(
            check(|d| d.crafting.materials[1].item = 4).is_err(),
            "twice"
        );
        let first = |d: &mut Defs, f: fn(&mut StatFormula)| f(&mut d.crafting.products[0].stats[0]);
        assert!(check(|d| first(d, |s| s.from[0].weight += 1)).is_err());
        assert!(check(|d| first(d, |s| s.from.clear())).is_err());
        assert!(check(|d| first(d, |s| s.from[1].of = s.from[0].of)).is_err());
        assert!(check(|d| first(d, |s| s.from[1].less = true)).is_err());
    }

    #[test]
    fn a_products_recipes_are_of_materials_and_each_mostly_of_its_own() {
        let recipe = |d: &mut Defs, f: fn(&mut Vec<(u16, u16)>)| {
            let recipes = d.fabricator.recipes.iter_mut();
            let mut boards = recipes.filter(|r| r.output.0 == 140);
            f(&mut boards.next().unwrap().inputs);
        };
        assert!(check(|d| recipe(d, |i| i[0].0 = 1)).is_err(), "wrenches");
        assert!(check(|d| recipe(d, |i| i[1].1 = i[0].1)).is_err(), "even");
        assert!(
            check(|d| recipe(d, |i| i[0].0 = 100)).is_err(),
            "as the other"
        );
        assert!(check(|d| d.fabricator.recipes.retain(|r| r.output.0 != 140)).is_err());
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
