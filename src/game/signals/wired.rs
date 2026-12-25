//! How a thing on signal wires is set, and what it sends.

use serde::{Deserialize, Serialize};

use super::{Sense, LAYERS};
use crate::game::defs::SignalsDef;
use crate::game::level::Level;

/// What is asked of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Op {
    #[default]
    Above,
    Below,
    Equal,
}

impl Op {
    pub const ALL: [Op; 3] = [Op::Above, Op::Below, Op::Equal];

    /// Whether `a` is above, below or equal to `b`.
    pub fn holds(self, a: i32, b: i32) -> bool {
        match self {
            Op::Above => a > b,
            Op::Below => a < b,
            Op::Equal => a == b,
        }
    }
}

/// [`Wired::memory`] of a rule that was just set: whatever it finds, it acts.
pub(super) const AFRESH: i32 = 3;

/// How one thing on signal wires is set. Kept on its level once it is not
/// as it was built ([`Wired::default`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Wired {
    /// The layer it goes by; `None` for the lowest there is, 0 for none.
    pub reads: Option<u8>,
    /// The layer it sends on, the same way.
    pub sends: Option<u8>,
    /// What a sensor reads.
    pub sense: Sense,
    pub op: Op,
    /// What a wire's number is compared with; what a button or a switch
    /// sends, less 1 ([`Wired::gives`]).
    pub number: i32,
    /// A button: the ticks it still sends, and one. What goes by a wire: 0
    /// before its first look, then 1 while its rule does not hold, 2 while
    /// it does, and 3 when it was just set.
    pub memory: i32,
    /// What it sends now.
    pub out: i32,
}

impl Wired {
    /// How the thing at `at` is set.
    pub fn at(level: &Level, at: (u16, u16)) -> Self {
        level.wired.get(&at).copied().unwrap_or_default()
    }

    /// What a button or a switch sends: 1 as it is built.
    pub fn gives(&self) -> i32 {
        self.number.saturating_add(1)
    }

    /// Keep it on `level`, if there is anything to keep.
    pub(crate) fn keep(self, level: &mut Level, at: (u16, u16)) {
        if self == Self::default() {
            level.wired.remove(&at);
        } else {
            level.wired.insert(at, self);
        }
    }

    /// Whether what a save says can be.
    pub fn is_valid(&self, def: &SignalsDef) -> bool {
        let layer = |l: Option<u8>| l.is_none_or(|l| l <= LAYERS);
        let most = def.button_ticks as i32 + 1;
        layer(self.reads)
            && layer(self.sends)
            && self.number.saturating_abs() <= def.most + 1
            && (0..=most.max(AFRESH)).contains(&self.memory)
    }
}
