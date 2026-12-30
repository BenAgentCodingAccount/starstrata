//! The automatic airlocks of the suit rooms, at the station's west end and on
//! its docking bridge: an example of signal wires (`docs/design/signals.md`),
//! and the ways out that keep the station's air in.
//!
//! In each, one teal wire under the room carries its air pressure in kilopascals, and
//! 1000 more while nobody is going out: a logic box adds that for as long as
//! the two switches (one in the room, one outside its door) don't make
//! exactly 1 on their pink wire, so either turns it round. Then:
//!
//! - the outer airlock is unsealed below 5: going out, and no air left;
//! - the inner door opens above 1090: coming in, and enough air;
//! - the pump, into the station's blue pipe, runs below 500: going out;
//! - the vent is on above 500: coming in.

use std::collections::BTreeMap;

use crate::game::signals::{Op, Wired};
use crate::game::world::{Heading, SubfloorKind, TileKind, TileMap, TileState};

const PINK: SubfloorKind = SubfloorKind::Wire1;
const TEAL: SubfloorKind = SubfloorKind::Wire2;

/// A tile, and the way what stands on it faces.
type Facing = ((u16, u16), Heading);

/// Where the parts of an automatic airlock are.
#[derive(Debug, Clone, Copy)]
pub struct Automatic {
    /// The airlock out to space.
    pub outer: (u16, u16),
    /// The door into the station.
    pub inner: (u16, u16),
    /// The switch in the room, and the one outside its door.
    pub switches: [Facing; 2],
    /// The sensor that reads the room's air.
    pub sensor: Facing,
    /// The pump that empties the room, blowing into the pipe ahead of it.
    pub pump: Facing,
    /// The vent that fills it again.
    pub vent: (u16, u16),
    /// The logic box: its back on the pink wire, the teal one ahead.
    pub logic: Facing,
    /// The tiles the pink wire runs under.
    pink: &'static [(u16, u16)],
    /// The tiles the teal wire runs under.
    teal: &'static [(u16, u16)],
    /// How far the tiles of both lie from where they run ([`Self::moved`]).
    by: (i16, i16),
}

/// The suit room at the corridor's west end.
pub const SUIT_ROOM: Automatic = Automatic {
    outer: (62, 90),
    inner: (68, 90),
    switches: [((64, 91), Heading::S), ((69, 91), Heading::S)],
    sensor: ((63, 91), Heading::S),
    pump: ((66, 91), Heading::E),
    vent: (65, 91),
    logic: ((67, 89), Heading::S),
    // Round through the walls to the logic box's back.
    pink: &[
        (64, 90),
        (65, 90),
        (66, 90),
        (67, 90),
        (68, 90),
        (69, 90),
        (68, 89),
        (68, 88),
        (67, 88),
    ],
    teal: &[
        (62, 90),
        (63, 90),
        (64, 90),
        (65, 90),
        (66, 90),
        (67, 90),
        (68, 90),
        (65, 91),
        (66, 91),
    ],
    by: (0, 0),
};

/// The suit room on the docking bridge ([`super::pier`]).
pub const EVA_ROOM: Automatic = Automatic {
    outer: (119, 94),
    inner: (121, 92),
    switches: [((122, 97), Heading::W), ((122, 91), Heading::N)],
    sensor: ((122, 96), Heading::W),
    pump: ((122, 94), Heading::N),
    vent: (122, 95),
    logic: ((120, 93), Heading::S),
    pink: &[
        (121, 91),
        (121, 92),
        (120, 92),
        (121, 93),
        (121, 94),
        (121, 95),
        (121, 96),
        (121, 97),
    ],
    teal: &[
        (119, 94),
        (120, 94),
        (121, 92),
        (121, 93),
        (121, 94),
        (121, 95),
        (121, 96),
        (121, 97),
        (122, 94),
        (122, 95),
    ],
    by: (0, 0),
};

/// `(x, y)`, `by` further on.
const fn on((x, y): (u16, u16), by: (i16, i16)) -> (u16, u16) {
    (x.wrapping_add_signed(by.0), y.wrapping_add_signed(by.1))
}

/// `f`, `by` further on.
const fn part(f: Facing, by: (i16, i16)) -> Facing {
    (on(f.0, by), f.1)
}

impl Automatic {
    /// The same one, `by` further on.
    pub const fn moved(self, by: (i16, i16)) -> Self {
        Self {
            outer: on(self.outer, by),
            inner: on(self.inner, by),
            switches: [part(self.switches[0], by), part(self.switches[1], by)],
            sensor: part(self.sensor, by),
            pump: part(self.pump, by),
            vent: on(self.vent, by),
            logic: part(self.logic, by),
            pink: self.pink,
            teal: self.teal,
            by: (self.by.0 + by.0, self.by.1 + by.1),
        }
    }

    /// Put what the airlock is made of onto the station's level 0, `map`.
    pub(crate) fn build(&self, map: &mut TileMap) {
        let things = [
            (self.switches[0], TileKind::SignalSwitch),
            (self.switches[1], TileKind::SignalSwitch),
            (self.sensor, TileKind::SignalSensor),
            (self.pump, TileKind::GasPump),
            (self.logic, TileKind::LogicBox),
        ];
        for (((x, y), heading), kind) in things {
            let _ = map.set_tile(x, y, kind);
            let _ = map.set_heading(x, y, heading);
        }
        let ((px, py), _) = self.pump;
        let _ = map.set_state(px, py, TileState::Machine { on: false });
        let open = TileState::Door { open: true };
        let _ = map.set_state(self.inner.0, self.inner.1, open);
        for (kind, tiles) in [(PINK, self.pink), (TEAL, self.teal)] {
            for &at in tiles {
                let (x, y) = on(at, self.by);
                let laid = map.laid(x, y).with(kind);
                let _ = map.set_laid(x, y, laid);
            }
        }
    }

    /// How each part is set. The wire carries what it goes on carrying from
    /// the first tick on, so everything stays as [`Self::build`] leaves it:
    /// the door open, the vent on, the pump off.
    fn rules(&self) -> [((u16, u16), Wired); 6] {
        let teal = Some(2);
        let on_teal = |op, number| Wired {
            reads: teal,
            op,
            number,
            ..Wired::default()
        };
        let going = Wired {
            sends: teal,
            op: Op::Unlike,
            number: 1,
            more: 999,
            out: 1000,
            ..Wired::default()
        };
        let sensor = Wired {
            sends: teal,
            out: 101,
            ..Wired::default()
        };
        [
            (self.logic.0, going),
            (self.sensor.0, sensor),
            (self.outer, on_teal(Op::Below, 5)),
            (self.inner, on_teal(Op::Above, 1090)),
            (self.pump.0, on_teal(Op::Below, 500)),
            (self.vent, on_teal(Op::Above, 500)),
        ]
    }
}

/// How the parts of `both` are set.
pub(crate) fn rules(both: &[Automatic]) -> BTreeMap<(u16, u16), Wired> {
    both.iter().flat_map(Automatic::rules).collect()
}
