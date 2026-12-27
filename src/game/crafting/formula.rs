//! Working out what is made: whole numbers only, so that every machine gets
//! the same. A stat is from 0 to [`FULL`]: first the best it can be, by what
//! is in each slot and its grade, then as much of that as the maker's skill
//! reaches. There is no luck in it.

use super::{ItemVariants, Ware};
use crate::game::defs::{
    scaled, CraftStat, Defs, FormulaInput, FormulaTerm, RecipeSlot, StatFormula, PLAIN,
    WHOLE_WEIGHT,
};

/// The most of anything.
pub const FULL: u32 = 1000;
/// How good a component nobody can say anything of is.
const BOUGHT: u32 = 500;

/// `a / b`, to the nearest.
fn divided(a: u64, b: u64) -> u32 {
    ((a + b / 2) / b.max(1)) as u32
}

/// How good something is at one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub stat: CraftStat,
    /// The most what it is made of allows.
    pub best: u16,
    /// What its maker gets out of that.
    pub reached: u16,
}

/// What there is of what `term` counts in `slot`, filled with `ware`: out of
/// [`FULL`], more for a good grade. Whether it is known at all comes with it.
fn counted(defs: &Defs, variants: &ItemVariants, term: &FormulaTerm, ware: Ware) -> (u32, bool) {
    let (much, lift, known) = match term.of {
        FormulaInput::Has(prop) => {
            let props = defs.crafting.material(ware.item).map(|m| &m.props);
            let much = props.and_then(|p| p.get(prop)).unwrap_or(0);
            let grade = super::grade::grade_of(variants, ware.variant);
            (u32::from(much) * 10, defs.crafting.lift(grade), true)
        }
        FormulaInput::Is(stat) => {
            let made = ware.variant.and_then(|id| variants.get(id));
            let good = made.and_then(|r| r.stat(stat)).map(u32::from);
            (good.unwrap_or(BOUGHT), PLAIN, good.is_some())
        }
    };
    let much = if term.less {
        FULL - much.min(FULL)
    } else {
        much
    };
    (scaled(much, lift), known)
}

/// What `formulas` come to for something with `slots` filled with `fill`, in
/// their order, made by someone at `level`. Nothing where all of it is parts
/// nobody can say anything of.
pub fn outcomes(
    defs: &Defs,
    variants: &ItemVariants,
    formulas: &[StatFormula],
    (slots, fill): (&[RecipeSlot], &[Ware]),
    level: u8,
) -> Vec<Outcome> {
    let reach = defs.crafting.reach(level);
    let mut any_known = false;
    let mut of = |formula: &StatFormula| {
        let each = formula.from.iter().filter_map(|term| {
            let at = slot_of(defs, slots, term)?;
            let (much, known) = counted(defs, variants, term, *fill.get(at)?);
            any_known |= known;
            Some(u64::from(term.weight) * u64::from(much))
        });
        let best = divided(each.sum(), WHOLE_WEIGHT.into()).min(FULL);
        Outcome {
            stat: formula.stat,
            best: best as u16,
            reached: scaled(best, reach) as u16,
        }
    };
    let all = formulas.iter().map(&mut of).collect();
    match any_known {
        true => all,
        false => Vec::new(),
    }
}

/// Which of `slots` is the one `term` is of.
pub fn slot_of(defs: &Defs, slots: &[RecipeSlot], term: &FormulaTerm) -> Option<usize> {
    match term.slot.is_empty() {
        true => (!slots.is_empty()).then_some(0),
        false => slots.iter().position(|s| defs.slot_name(s) == term.slot),
    }
}

#[cfg(test)]
mod tests {
    use super::super::grade::{graded, FINEST};
    use super::*;
    use crate::game::GameEngine;

    const STEEL: u16 = 4;
    const TITANIUM: u16 = 99;
    const COPPER: u16 = 148;
    const FLUX: u16 = 101;
    const QUARTZ: u16 = 154;
    const CAPACITOR: u16 = 141;
    const CHASSIS: u16 = 146;

    fn come_to(item: u16, fill: &[Ware], level: u8) -> Vec<(CraftStat, u16, u16)> {
        let (defs, variants) = (Defs::builtin(), ItemVariants::default());
        let slots = &defs.fabricator.makes(item).unwrap().slots;
        let formulas = defs.crafting.stats_of(item);
        let all = outcomes(defs, &variants, formulas, (slots, fill), level);
        all.iter().map(|o| (o.stat, o.best, o.reached)).collect()
    }

    #[test]
    fn a_stat_is_the_weighted_sum_of_what_is_in_its_slots() {
        // Hardness 62, density 70, melting point 60, thermal mass 25.
        assert_eq!(
            come_to(CHASSIS, &[STEEL.into()], 10),
            [
                (CraftStat::Integrity, 639, 639),
                (CraftStat::Lightness, 300, 300),
                (CraftStat::HeatTolerance, 460, 460),
            ]
        );
        // The core holds the energy, the plates carry it: what one is made
        // of does nothing to the other.
        let of = |plates: u16, core: u16| {
            let all = come_to(CAPACITOR, &[plates.into(), core.into()], 10);
            (all[0].1, all[1].1)
        };
        assert_eq!(of(COPPER, FLUX), (736 + 156, 736 + 96));
        assert_eq!(of(COPPER, QUARTZ), (304 + 156, 736 + 4));
    }

    #[test]
    fn skill_reaches_more_of_the_same_ceiling() {
        let of = |level| come_to(CHASSIS, &[TITANIUM.into()], level)[1];
        let (none, some, all) = (of(0), of(5), of(10));
        assert_eq!((none.1, some.1, all.1), (580, 580, 580));
        assert_eq!((none.2, some.2, all.2), (377, 479, 580));
        assert_eq!(of(u8::MAX), all);
    }

    #[test]
    fn a_grade_moves_the_ceiling() {
        let mut engine = GameEngine::new_with_test_room();
        let mut of = |grade| {
            let item = STEEL;
            let variant = graded(&mut engine.ecs, item, grade);
            let (defs, variants) = (Defs::builtin(), engine.ecs.resource());
            let slots = &defs.fabricator.makes(CHASSIS).unwrap().slots;
            let formulas = defs.crafting.stats_of(CHASSIS);
            let fill = [Ware { item, variant }];
            outcomes(defs, variants, formulas, (slots, &fill), 10)[1].best
        };
        assert_eq!((of(1), of(5), of(FINEST)), (240, 300, 375));
    }

    #[test]
    fn nothing_goes_over_and_the_unknown_say_nothing() {
        let tungsten = come_to(CHASSIS, &[152.into()], 10);
        assert!(tungsten.iter().all(|o| u32::from(o.1) <= FULL));
        assert_eq!(come_to(85, &[CHASSIS.into(), 142.into()], 10), []);
    }
}
