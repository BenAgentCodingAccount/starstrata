//! Reagents (`docs/design/medical.md`, decision 11): the kinds, and a mix
//! of them in hundredths of a unit, as a body's bloodstream or stomach or
//! a bottle or syringe holds it. What each one does is in `reagents.ron`.

use serde::{Deserialize, Serialize};

/// A reagent (tg's names).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum Reagent {
    #[default]
    Bicaridine,
    Kelotane,
    Dylovene,
    Dexalin,
    Inaprovaline,
    Epinephrine,
    Tricordrazine,
    SalineGlucose,
    Coagulant,
    Alkysine,
    Imidazoline,
    Peridaxon,
}

impl Reagent {
    /// How many kinds there are.
    pub const COUNT: usize = 12;

    /// Every kind, in order.
    pub const ALL: [Reagent; Reagent::COUNT] = [
        Reagent::Bicaridine,
        Reagent::Kelotane,
        Reagent::Dylovene,
        Reagent::Dexalin,
        Reagent::Inaprovaline,
        Reagent::Epinephrine,
        Reagent::Tricordrazine,
        Reagent::SalineGlucose,
        Reagent::Coagulant,
        Reagent::Alkysine,
        Reagent::Imidazoline,
        Reagent::Peridaxon,
    ];

    /// Its place in [`Reagent::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// An amount of each reagent, in hundredths of a unit (a syringe holds
/// 1500). The default is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Reagents(pub [u32; Reagent::COUNT]);

impl Reagents {
    /// A mix of `amounts`.
    pub fn of(amounts: &[(Reagent, u32)]) -> Self {
        let mut mix = Reagents::default();
        for &(reagent, amount) in amounts {
            mix.add(reagent, amount);
        }
        mix
    }

    /// How much of `reagent` there is.
    pub fn get(&self, reagent: Reagent) -> u32 {
        self.0[reagent.index()]
    }

    /// Add `amount` of `reagent`.
    pub fn add(&mut self, reagent: Reagent, amount: u32) {
        let slot = &mut self.0[reagent.index()];
        *slot = slot.saturating_add(amount);
    }

    /// Take up to `amount` of `reagent`; returns how much was taken.
    pub fn remove(&mut self, reagent: Reagent, amount: u32) -> u32 {
        let slot = &mut self.0[reagent.index()];
        let taken = amount.min(*slot);
        *slot -= taken;
        taken
    }

    /// Add every reagent of `other`.
    pub fn add_all(&mut self, other: &Reagents) {
        for (mine, theirs) in self.0.iter_mut().zip(other.0) {
            *mine = mine.saturating_add(theirs);
        }
    }

    /// Everything together.
    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }

    /// Whether there is nothing.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&a| a == 0)
    }

    /// The reagents there are, with their amounts, in [`Reagent::ALL`]
    /// order.
    pub fn present(&self) -> impl Iterator<Item = (Reagent, u32)> + '_ {
        Reagent::ALL
            .into_iter()
            .map(|r| (r, self.get(r)))
            .filter(|&(_, a)| a > 0)
    }

    /// Take out up to `amount` altogether, from each reagent in proportion
    /// to how much of it there is (what rounding leaves goes to the first
    /// ones in order). Returns what was taken.
    pub fn take(&mut self, amount: u32) -> Reagents {
        let total = self.total();
        let want = amount.min(total);
        let mut out = Reagents::default();
        if want == 0 {
            return out;
        }
        for (i, slot) in self.0.iter_mut().enumerate() {
            let share = (u64::from(*slot) * u64::from(want) / u64::from(total)) as u32;
            *slot -= share;
            out.0[i] = share;
        }
        let mut short = want - out.total();
        for (i, slot) in self.0.iter_mut().enumerate() {
            let more = short.min(*slot);
            *slot -= more;
            out.0[i] += more;
            short -= more;
        }
        out
    }
}
