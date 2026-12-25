//! The subfloor layer: things laid on a tile's subfloor, under its floor
//! plate (five layers of pipe, three of power cable, three of signal wire). [`SubfloorKind`] is one
//! kind of thing, [`SubfloorSet`] the kinds lying on one tile. A
//! [`super::TileMap`] keeps one set per tile ([`super::TileMap::laid`]).
//!
//! The rules (what each kind costs, which tiles it is laid on, what it
//! joins when drawn) are in `assets/defs/subfloor.ron`; laying and taking
//! up are in `crate::game::subfloor`. A thing is laid only on bare
//! subfloor and stays when a floor is built over it: the plate hides it,
//! and taking the plate up shows it again ([`subfloor_exposed`]).

use serde::{Deserialize, Serialize};

use super::TileKind;

/// A kind of thing laid on the subfloor. Its stats are in `subfloor.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SubfloorKind {
    /// Pipe, layer 1: carries gas (`crate::game::pipes`).
    Pipe1,
    /// Pipe, layer 2: apart from the others.
    Pipe2,
    /// Pipe, layer 3: apart from the others.
    Pipe3,
    /// Pipe, layer 4: apart from the others.
    Pipe4,
    /// Pipe, layer 5: apart from the others.
    Pipe5,
    /// Power cable, layer 1: joins machines, lamps, risers, wall lights
    /// and reactors into power networks (`crate::game::power`).
    Cable,
    /// Power cable, layer 2: a network apart from layer 1's.
    Cable2,
    /// Power cable, layer 3.
    Cable3,
    /// Signal wire, layer 1: carries a number (`crate::game::signals`).
    Wire1,
    /// Signal wire, layer 2: apart from the others.
    Wire2,
    /// Signal wire, layer 3: apart from the others.
    Wire3,
}

impl SubfloorKind {
    /// Every kind, in declaration order. A kind's place here is its bit
    /// in a [`SubfloorSet`] and in saves, and the order they are drawn in,
    /// wires over pipes.
    pub const ALL: [SubfloorKind; 11] = [
        SubfloorKind::Pipe1,
        SubfloorKind::Pipe2,
        SubfloorKind::Pipe3,
        SubfloorKind::Pipe4,
        SubfloorKind::Pipe5,
        SubfloorKind::Cable,
        SubfloorKind::Cable2,
        SubfloorKind::Cable3,
        SubfloorKind::Wire1,
        SubfloorKind::Wire2,
        SubfloorKind::Wire3,
    ];

    /// The power layer it carries (1 to 3), or `None` when it is no cable.
    pub const fn power_layer(self) -> Option<u8> {
        match self {
            SubfloorKind::Cable => Some(1),
            SubfloorKind::Cable2 => Some(2),
            SubfloorKind::Cable3 => Some(3),
            _ => None,
        }
    }

    /// The pipe layer it is (1 to 5), or `None` when it is no pipe.
    pub const fn pipe_layer(self) -> Option<u8> {
        match self {
            SubfloorKind::Pipe1 => Some(1),
            SubfloorKind::Pipe2 => Some(2),
            SubfloorKind::Pipe3 => Some(3),
            SubfloorKind::Pipe4 => Some(4),
            SubfloorKind::Pipe5 => Some(5),
            _ => None,
        }
    }

    /// The signal layer it is (1 to 3), or `None` when it is no signal wire.
    pub const fn signal_layer(self) -> Option<u8> {
        match self {
            SubfloorKind::Wire1 => Some(1),
            SubfloorKind::Wire2 => Some(2),
            SubfloorKind::Wire3 => Some(3),
            _ => None,
        }
    }

    /// The kind's bit in a [`SubfloorSet`].
    const fn bit(self) -> u16 {
        1 << (self as u8)
    }
}

/// The kinds of thing laid on one tile's subfloor: at most one of each.
/// One bit per [`SubfloorKind`], saved as that number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct SubfloorSet(u16);

impl SubfloorSet {
    /// Nothing laid.
    pub const EMPTY: SubfloorSet = SubfloorSet(0);

    /// The set holding only `kind`.
    pub const fn only(kind: SubfloorKind) -> Self {
        SubfloorSet(kind.bit())
    }

    /// The set saved as `bits`, or `None` when a bit names no kind.
    pub fn from_bits(bits: u16) -> Option<Self> {
        let known = SubfloorKind::ALL.iter().fold(0, |all, k| all | k.bit());
        (bits & !known == 0).then_some(SubfloorSet(bits))
    }

    /// The set as saved: one bit per kind.
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Whether nothing is laid.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether `kind` is laid.
    pub const fn contains(self, kind: SubfloorKind) -> bool {
        self.0 & kind.bit() != 0
    }

    /// The set with `kind` added.
    pub const fn with(self, kind: SubfloorKind) -> Self {
        SubfloorSet(self.0 | kind.bit())
    }

    /// The set with `kind` taken out.
    pub const fn without(self, kind: SubfloorKind) -> Self {
        SubfloorSet(self.0 & !kind.bit())
    }

    /// The kinds laid, in kind order.
    pub fn kinds(self) -> impl Iterator<Item = SubfloorKind> {
        SubfloorKind::ALL
            .into_iter()
            .filter(move |&k| self.contains(k))
    }
}

/// Whether a tile of `kind` leaves its subfloor bare, so what is laid on
/// it shows: only a Subfloor tile, the subfloor with no plate on it. Every
/// other kind that can stand over a subfloor (a floor, and whatever is
/// built on one) covers it.
pub const fn subfloor_exposed(kind: TileKind) -> bool {
    matches!(kind, TileKind::Subfloor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_adds_and_takes_out_kinds() {
        let set = SubfloorSet::EMPTY.with(SubfloorKind::Cable);
        assert!(set.contains(SubfloorKind::Cable));
        assert_eq!(set, SubfloorSet::only(SubfloorKind::Cable));
        assert_eq!(set.kinds().collect::<Vec<_>>(), vec![SubfloorKind::Cable]);
        assert!(set.without(SubfloorKind::Cable).is_empty());
    }

    #[test]
    fn bits_round_trip_and_unknown_bits_are_refused() {
        let set = SubfloorSet::only(SubfloorKind::Cable);
        assert_eq!(SubfloorSet::from_bits(set.bits()), Some(set));
        assert_eq!(SubfloorSet::from_bits(0), Some(SubfloorSet::EMPTY));
        assert_eq!(SubfloorSet::from_bits(0x8000), None);
    }

    #[test]
    fn only_bare_subfloor_shows_what_is_laid() {
        assert!(subfloor_exposed(TileKind::Subfloor));
        assert!(!subfloor_exposed(TileKind::Floor));
        assert!(!subfloor_exposed(TileKind::Machine));
    }
}
