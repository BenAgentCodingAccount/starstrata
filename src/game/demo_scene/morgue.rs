//! The station's morgue (`docs/design/bodies.md`): on level −1 under the
//! medbay and reached from it alone, by the ladder at [`MORGUE_LADDER`]. It
//! is a hull of its own beside the reactor hall and gets power, air and
//! water through the riser at [`MORGUE_RISER`]. Dim on purpose: one lamp by
//! the trays, one at the furnace.

use super::plan::Plan;

/// The top left corner of its walls, under the medbay's.
pub const MORGUE_MIN: (u16, u16) = (96, 78);

/// The ladder between the medbay and the morgue, on levels 0 and −1.
pub const MORGUE_LADDER: (u16, u16) = (98, 84);

/// The riser beside it, on both levels too.
pub const MORGUE_RISER: (u16, u16) = (98, 85);

/// The morgue: its trays along the north wall, two slabs, the ejection chute
/// out through the west wall, and behind a door the incinerator with an
/// intake of its own for the fumes.
pub const MORGUE_PLAN: Plan = Plan {
    origin: MORGUE_MIN,
    rows: &[
        "#################",
        "#==DDDDD=^=#=I^=#",
        "#=........=#=..=#",
        "#=........=#=..=#",
        "#=..Y..Y..=+=..=#",
        "E=........=%=V.=#",
        "#=h.......=######",
        "#=R.......=#*****",
        "#=V......G=#*****",
        "#==========#*****",
        "############*****",
    ],
};
