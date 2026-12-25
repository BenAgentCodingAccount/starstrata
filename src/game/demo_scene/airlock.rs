//! The suit room's automatic airlock, at the station's west end: an example
//! of signal wires (`docs/design/signals.md`), and the way out that keeps
//! the station's air in.
//!
//! One teal wire under the room carries its air pressure in kilopascals, and
//! 1000 more while nobody is going out: a logic box adds that for as long as
//! the two switches (one in the room, one in the corridor) don't make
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

/// The airlock out to space.
pub const OUTER: (u16, u16) = (62, 90);
/// The door to the corridor.
pub const INNER: (u16, u16) = (68, 90);
/// The switch in the room, and the one in the corridor.
pub const SWITCHES: [(u16, u16); 2] = [(64, 91), (69, 91)];
/// The sensor that reads the room's air.
pub const SENSOR: (u16, u16) = (63, 91);
/// The pump that empties the room.
pub const PUMP: (u16, u16) = (66, 91);
/// The vent that fills it again.
pub const VENT: (u16, u16) = (65, 91);
/// The logic box.
pub const BOX: (u16, u16) = (67, 89);

/// Put what the airlock is made of onto the station's level 0, `map`.
pub(super) fn build(map: &mut TileMap) {
    let things = [
        (SWITCHES[0], TileKind::SignalSwitch, Heading::S),
        (SWITCHES[1], TileKind::SignalSwitch, Heading::S),
        (SENSOR, TileKind::SignalSensor, Heading::S),
        // It blows into the pipe east of it.
        (PUMP, TileKind::GasPump, Heading::E),
        (BOX, TileKind::LogicBox, Heading::S),
    ];
    for ((x, y), kind, heading) in things {
        let _ = map.set_tile(x, y, kind);
        let _ = map.set_heading(x, y, heading);
    }
    let off = TileState::Machine { on: false };
    let _ = map.set_state(PUMP.0, PUMP.1, off);
    let open = TileState::Door { open: true };
    let _ = map.set_state(INNER.0, INNER.1, open);
    let row = |from: u16, to: u16| (from..=to).map(|x| (x, 90));
    // Round through the walls to the logic box's back.
    let round = [(68, 89), (68, 88), (67, 88)];
    let pink = row(64, 69).chain(round);
    let teal = row(OUTER.0, INNER.0).chain([VENT, PUMP]);
    for (kind, (x, y)) in pink.map(|at| (PINK, at)).chain(teal.map(|at| (TEAL, at))) {
        let laid = map.laid(x, y).with(kind);
        let _ = map.set_laid(x, y, laid);
    }
}

/// How each part is set. The wire carries what it goes on carrying from
/// the first tick on, so everything stays as [`build`] leaves it: the door open,
/// the vent on, the pump off.
pub(crate) fn rules() -> BTreeMap<(u16, u16), Wired> {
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
        (BOX, going),
        (SENSOR, sensor),
        (OUTER, on_teal(Op::Below, 5)),
        (INNER, on_teal(Op::Above, 1090)),
        (PUMP, on_teal(Op::Below, 500)),
        (VENT, on_teal(Op::Above, 500)),
    ]
    .into()
}
