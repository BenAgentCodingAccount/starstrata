//! Working out what is made: whole numbers only, so that every machine gets
//! the same. Everything a formula counts is from 0 to [`FULL`], and so is
//! what comes out.

use super::{Feedstock, Portion};
use crate::game::defs::{
    CraftingDef, FormulaInput, FormulaTerm, MaterialProps, StatFormula, MAX_SKILL, WHOLE_WEIGHT,
};

/// The most of anything.
pub const FULL: u32 = 1000;

/// All a formula can count: the materials mixed, and the maker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Inputs {
    density: u32,
    hardness: u32,
    conductivity: u32,
    specific_heat: u32,
    melting_point: u32,
    malleability: u32,
    energy_density: u32,
    /// The maker's skill, as far as it shows.
    skill: u32,
    /// What the materials' grades make of all of it, in 1/1000.
    lift: u32,
}

/// `a / b`, to the nearest.
fn divided(a: u64, b: u64) -> u32 {
    ((a + b / 2) / b.max(1)) as u32
}

/// The thermal mass of something of `density` and `specific_heat`, each out
/// of [`FULL`].
pub fn thermal_mass(density: u32, specific_heat: u32) -> u32 {
    divided(u64::from(density) * u64::from(specific_heat), FULL.into())
}

impl Inputs {
    /// `materials`, each as much as there is of it, in the hands of someone
    /// at `level`.
    pub fn new(def: &CraftingDef, materials: &[Portion], level: u8) -> Self {
        let all: u64 = materials.iter().map(|m| u64::from(m.count)).sum();
        let mean = |of: fn(&MaterialProps) -> u8| {
            let each = materials.iter();
            let sum = each.map(|m| u64::from(of(&m.props)) * u64::from(m.count));
            divided(sum.sum::<u64>() * u64::from(FULL), all * 100)
        };
        let lifts = materials.iter();
        let lifts = lifts.map(|m| u64::from(def.lift(m.grade)) * u64::from(m.count));
        let malleability = mean(|p| p.malleability);
        // What can be shaped well shows what its maker can do.
        let shows = def.skill_floor * FULL + (FULL - def.skill_floor) * malleability;
        let level = u64::from(level.min(MAX_SKILL));
        Self {
            density: mean(|p| p.density),
            hardness: mean(|p| p.hardness),
            conductivity: mean(|p| p.conductivity),
            specific_heat: mean(|p| p.specific_heat),
            melting_point: mean(|p| p.melting_point),
            malleability,
            energy_density: mean(|p| p.energy_density),
            skill: divided(level * u64::from(shows), u64::from(MAX_SKILL) * 1000),
            lift: match all {
                0 => 1000,
                all => divided(lifts.sum(), all),
            },
        }
    }

    /// How much there is of what `term` counts.
    fn of(&self, term: FormulaTerm) -> u32 {
        let much = match term.of {
            FormulaInput::Density => self.density,
            FormulaInput::Hardness => self.hardness,
            FormulaInput::Conductivity => self.conductivity,
            FormulaInput::SpecificHeat => self.specific_heat,
            FormulaInput::MeltingPoint => self.melting_point,
            FormulaInput::Malleability => self.malleability,
            FormulaInput::EnergyDensity => self.energy_density,
            FormulaInput::ThermalMass => thermal_mass(self.density, self.specific_heat),
            FormulaInput::CraftSkill => self.skill,
        };
        match term.less {
            true => FULL - much.min(FULL),
            false => much,
        }
    }

    /// What `formula` comes to, never over [`FULL`].
    pub fn stat(&self, formula: &StatFormula) -> u16 {
        let parts = formula.from.iter();
        let sum = parts.map(|&t| u64::from(t.weight) * u64::from(self.of(t)));
        let sum = sum.sum::<u64>() * u64::from(self.lift);
        divided(sum, u64::from(WHOLE_WEIGHT) * 1000).min(FULL) as u16
    }
}

/// How many of each kind there are in `from`, whatever each is made of.
pub(super) fn by_kind(from: &[Feedstock]) -> Vec<(u16, u16)> {
    let mut kinds: Vec<(u16, u16)> = Vec::new();
    for f in from {
        match kinds.iter_mut().find(|(kind, _)| *kind == f.item) {
            Some((_, count)) => *count += f.count,
            None => kinds.push((f.item, f.count)),
        }
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::super::grade::{FINEST, NORMAL};
    use super::*;
    use crate::game::defs::{CraftStat, Defs};

    fn def() -> &'static CraftingDef {
        &Defs::builtin().crafting
    }

    fn props(item: u16) -> MaterialProps {
        def().material(item).unwrap().props
    }

    fn some(item: u16, count: u16) -> Portion {
        let (props, grade) = (props(item), NORMAL);
        Portion {
            props,
            grade,
            count,
        }
    }

    fn formula(from: &[(FormulaInput, u32, bool)]) -> StatFormula {
        let term = |&(of, weight, less)| FormulaTerm { of, weight, less };
        StatFormula {
            stat: CraftStat::Integrity,
            from: from.iter().map(term).collect(),
        }
    }

    const STEEL: u16 = 4;
    const PLASTIC: u16 = 117;

    #[test]
    fn a_stat_is_the_weighted_sum_and_always_the_same() {
        // Steel: hardness 62, density 70.
        let inputs = Inputs::new(def(), &[some(STEEL, 4)], 0);
        let f = formula(&[
            (FormulaInput::Hardness, 7500, false),
            (FormulaInput::Density, 2500, true),
        ]);
        // 0.75 x 620 + 0.25 x (1000 - 700)
        assert_eq!(inputs.stat(&f), 540);
        // The order things are put in or counted in changes nothing.
        let mix = [some(STEEL, 3), some(PLASTIC, 1)];
        let other = [mix[1], mix[0]];
        let turned = StatFormula {
            from: f.from.iter().rev().copied().collect(),
            ..f.clone()
        };
        let (a, b) = (Inputs::new(def(), &mix, 5), Inputs::new(def(), &other, 5));
        assert_eq!(a, b);
        assert_eq!(a.stat(&f), b.stat(&turned));
        // Three of steel to one of plastic: hardness 50, density 55.5.
        assert_eq!((a.hardness, a.density), (500, 555));
    }

    #[test]
    fn every_product_comes_out_as_pinned() {
        // Whole numbers only: the same on every machine. Changes with
        // crafting.ron.
        let of = |item: u16, made: &[(u16, u16)], level: u8| {
            let mix: Vec<_> = made.iter().map(|&(i, n)| some(i, n)).collect();
            let inputs = Inputs::new(def(), &mix, level);
            let product = def().product(item).unwrap();
            let stats = product.stats.iter().map(|s| inputs.stat(s));
            stats.collect::<Vec<_>>()
        };
        assert_eq!(of(146, &[(4, 4)], 5), PINNED_STEEL);
        assert_eq!(of(146, &[(99, 4)], 5), PINNED_TITANIUM);
    }
    const PINNED_STEEL: [u16; 3] = [573, 315, 442];
    const PINNED_TITANIUM: [u16; 3] = [559, 526, 475];

    #[test]
    fn nothing_leaves_the_scale() {
        let props = MaterialProps {
            density: 100,
            hardness: 100,
            conductivity: 100,
            specific_heat: 100,
            melting_point: 100,
            malleability: 100,
            energy_density: 100,
        };
        let most = Portion {
            props,
            grade: FINEST,
            count: u16::MAX,
        };
        let inputs = Inputs::new(def(), &[most; 4], u8::MAX);
        for s in def().products.iter().flat_map(|p| &p.stats) {
            assert!(u32::from(inputs.stat(s)) <= FULL);
        }
        let all = formula(&[(FormulaInput::CraftSkill, WHOLE_WEIGHT, false)]);
        assert_eq!(inputs.stat(&all), 1000);
        assert_eq!(Inputs::new(def(), &[], 10).stat(&all), 400, "of nothing");
    }

    #[test]
    fn thermal_mass_takes_both_density_and_specific_heat() {
        assert_eq!(thermal_mass(700, 350), 245);
        assert_eq!(thermal_mass(1000, 1000), 1000);
        assert_eq!(thermal_mass(0, 1000), 0);
        // Plastic takes far more heat for its mass than steel, but there is
        // so little of it that a piece of steel soaks up more.
        let (steel, plastic) = (props(STEEL), props(PLASTIC));
        assert!(plastic.specific_heat > steel.specific_heat);
        let f = formula(&[(FormulaInput::ThermalMass, WHOLE_WEIGHT, false)]);
        let of = |item| Inputs::new(def(), &[some(item, 1)], 0).stat(&f);
        assert_eq!((of(STEEL), of(PLASTIC)), (245, 91));
    }

    #[test]
    fn a_grade_lifts_all_that_is_made_of_it_and_a_normal_one_nothing() {
        let f = formula(&[(FormulaInput::Hardness, WHOLE_WEIGHT, false)]);
        let of = |grade| {
            let steel = Portion {
                grade,
                ..some(STEEL, 1)
            };
            Inputs::new(def(), &[steel], 0).stat(&f)
        };
        assert_eq!((of(1), of(NORMAL), of(FINEST)), (496, 620, 775));
    }

    #[test]
    fn skill_shows_more_in_what_can_be_shaped() {
        let f = formula(&[(FormulaInput::CraftSkill, WHOLE_WEIGHT, false)]);
        let of = |item, level| Inputs::new(def(), &[some(item, 1)], level).stat(&f);
        // Copper (88) and flux crystal (6), from 40% of it up.
        assert_eq!((of(148, 10), of(101, 10)), (928, 436));
        assert_eq!(of(148, 5), 464);
        assert_eq!(of(148, 0), 0);
    }
}
