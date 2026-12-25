//! How a thing on signal wires is set, and what it sends.

use serde::{Deserialize, Serialize};

use super::{Sense, LAYERS};
use crate::game::defs::SignalsDef;
use crate::game::level::Level;

/// What is asked of a number, or done with two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Op {
    #[default]
    Above,
    Below,
    Equal,
    /// Anything but equal.
    Unlike,
    Add,
    Subtract,
    Multiply,
    /// Rounded towards 0; by 0 it is 0.
    Divide,
    /// Neither is 0.
    Both,
    /// Not both are 0.
    Either,
    /// Comes on with the first and goes off with the second, which wins.
    Hold,
    /// The first has not been 0 for as many ticks as the second.
    Wait,
}

impl Op {
    /// Every one, comparisons first.
    pub const ALL: [Op; 12] = [
        Op::Above,
        Op::Below,
        Op::Equal,
        Op::Unlike,
        Op::Add,
        Op::Subtract,
        Op::Multiply,
        Op::Divide,
        Op::Both,
        Op::Either,
        Op::Hold,
        Op::Wait,
    ];

    /// Those that compare: the ones a rule can be.
    pub const RULES: [Op; 4] = [Op::Above, Op::Below, Op::Equal, Op::Unlike];

    /// Whether `a` compares so with `b`; `false` for what is no comparison.
    pub fn holds(self, a: i32, b: i32) -> bool {
        match self {
            Op::Above => a > b,
            Op::Below => a < b,
            Op::Equal => a == b,
            Op::Unlike => a != b,
            _ => false,
        }
    }

    /// What it makes of `a` and `b`, for what is arithmetic; `None` for what
    /// is a question with yes and no for an answer.
    pub fn sum(self, a: i32, b: i32) -> Option<i32> {
        match self {
            Op::Add => Some(a.saturating_add(b)),
            Op::Subtract => Some(a.saturating_sub(b)),
            Op::Multiply => Some(a.saturating_mul(b)),
            Op::Divide => Some(a.checked_div(b).unwrap_or(0)),
            _ => None,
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
    /// The layer a logic box takes its second number from; `None` for
    /// [`Wired::number`] instead.
    pub second: Option<u8>,
    /// What a wire's number is compared with.
    pub number: i32,
    /// What a button or a switch sends, and a logic box for yes, less 1
    /// ([`Wired::gives`]).
    pub more: i32,
    /// A button: the ticks it still sends, and one. A logic box: whether it
    /// holds, or the ticks it has waited. What goes by a wire: 0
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

    /// What a button, a switch or a logic box's yes sends: 1 as it is built.
    pub fn gives(&self) -> i32 {
        self.more.saturating_add(1)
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
        let most = (def.button_ticks as i32 + 1).max(def.most);
        layer(self.reads)
            && layer(self.sends)
            && layer(self.second)
            && self.number.saturating_abs() <= def.most
            && self.more.saturating_abs() <= def.most + 1
            && (0..=most.max(AFRESH)).contains(&self.memory)
    }
}
