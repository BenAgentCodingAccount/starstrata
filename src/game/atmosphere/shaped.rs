//! Air beside what fills only part of its tile ([`TileShape`]): the open
//! part holds as much as its room, and passes air on through the sides it
//! leaves open. A tile no shape touches joins its neighbours as ever
//! ([`Joint::PLAIN`]).
//!
//! [`TileShape`]: crate::game::world::TileShape

use super::{holds_air, Atmosphere, GasMix};
use crate::game::world::{TileKind, TileMap, BESIDE, PARTS};

/// How two tiles side by side join: the room for air of each, in
/// thousandths of a tile, and how much of the side between them is open, in
/// [`PARTS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Joint {
    pub rooms: [u64; 2],
    pub gap: u64,
}

impl Joint {
    /// Two whole tiles.
    pub const PLAIN: Joint = Joint {
        rooms: [1000; 2],
        gap: PARTS as u64,
    };

    /// How the tile at `(x, y)` joins the one to its right, and the one
    /// below.
    pub fn from(map: &TileMap, (x, y): (u16, u16)) -> [Joint; 2] {
        if map.shapes().is_empty() {
            return [Joint::PLAIN; 2];
        }
        [(1, (x + 1, y)), (2, (x, y + 1))].map(|(side, beside)| Joint {
            rooms: [(x, y), beside].map(|(x, y)| map.room(x, y) as u64),
            gap: map.gap(x, y, side) as u64,
        })
    }

    /// The share of `amount` that the open part of the side lets by.
    pub fn through(&self, amount: u64) -> u64 {
        match self.gap == Joint::PLAIN.gap {
            true => amount,
            false => amount * self.gap / Joint::PLAIN.gap,
        }
    }
}

/// Whether air passes from the tile at `(x, y)` to the one on its side
/// `side` ([`crate::game::world::side_of`]): both hold air, and nothing
/// fills all of the side between them.
pub fn air_passes(map: &TileMap, x: u16, y: u16, side: usize) -> bool {
    let (dx, dy) = BESIDE[side];
    let to = x.checked_add_signed(dx).zip(y.checked_add_signed(dy));
    holds_air(map, x, y) && to.is_some_and(|(x, y)| holds_air(map, x, y)) && map.gap(x, y, side) > 0
}

impl GasMix {
    /// What a whole tile of this would be, when it fills `room` thousandths
    /// of one: as dense, so as hard a push.
    pub fn in_room(mut self, room: i64) -> GasMix {
        if room != 1000 {
            for amount in &mut self.amounts {
                let whole = u64::from(*amount) * 1000 / room.max(1) as u64;
                *amount = u32::try_from(whole).unwrap_or(u32::MAX);
            }
        }
        self
    }
}

/// Whether air at `(x, y)` could go straight out into space.
pub(super) fn is_open_to_space(map: &TileMap, x: u16, y: u16) -> bool {
    BESIDE.into_iter().enumerate().any(|(side, (dx, dy))| {
        let beside = x.checked_add_signed(dx).zip(y.checked_add_signed(dy));
        let space = beside.is_some_and(|(x, y)| map.tile(x, y) == Some(TileKind::Space));
        space && map.gap(x, y, side) > 0
    })
}

impl Atmosphere {
    /// The air at `(x, y)` of `map` as someone in it would feel it: what is
    /// there ([`Self::mix`]), as dense as it is in the room it has.
    pub fn air_at(&self, map: &TileMap, x: u16, y: u16) -> GasMix {
        self.mix(x, y).in_room(map.room(x, y))
    }

    /// Leave every tile filled with standard air as much of it as it has
    /// room for.
    pub(super) fn thin_shaped(&mut self, map: &TileMap) {
        for &(x, y) in map.shapes().keys() {
            let Some(idx) = self.idx(x, y) else { continue };
            let room = map.room(x, y) as u64;
            for row in &mut self.amounts {
                row[idx] = (u64::from(row[idx]) * room / 1000) as u32;
            }
            self.back_energy[idx] = self.mix(x, y).total() * u64::from(self.temperatures[idx]);
        }
    }
}
