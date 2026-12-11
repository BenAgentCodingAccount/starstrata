//! Which picture a tile shows: [`TileVisual`] and its file name.

use super::*;

/// How a tile should appear: a tile kind plus, for doors and airlocks, their
/// dynamic state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileVisual {
    Wall,
    Floor,
    DoorClosed,
    DoorOpen,
    AirlockSealed,
    AirlockOpen,
    Machine,
    MachineOff,
    Storage,
    Cable,
    /// Ground underneath the floor.
    Ground,
    /// Open space (the void outside a station).
    Space,
    /// A subfloor layer under a floor.
    Subfloor,
    /// Lamp: a powered light source.
    Lamp,
    /// Helm: the console a pilot flies the grid from.
    Helm,
    /// Open: a hole down to the level below.
    Open,
    /// Stairs, drawn per heading (the uphill one).
    Stairs,
    /// A ladder's bottom end (or a lone ladder), rising to a hatch.
    LadderUp,
    /// A ladder's top end: a hatch with the ladder going down.
    LadderDown,
    /// A ladder's middle, through a hatch both ways.
    LadderBoth,
    /// A cable riser.
    CableRiser,
    /// The roof of a room seen from above through Space. No tile kind of
    /// its own: it hides the room's tiles (`docs/design/z-levels.md`,
    /// *Drawing*).
    Roof,
}

impl TileVisual {
    /// Every visual, in a fixed order used to index per-visual sprite storage.
    pub const ALL: [TileVisual; 22] = [
        TileVisual::Wall,
        TileVisual::Floor,
        TileVisual::DoorClosed,
        TileVisual::DoorOpen,
        TileVisual::AirlockSealed,
        TileVisual::AirlockOpen,
        TileVisual::Machine,
        TileVisual::MachineOff,
        TileVisual::Storage,
        TileVisual::Cable,
        TileVisual::Ground,
        TileVisual::Space,
        TileVisual::Subfloor,
        TileVisual::Lamp,
        TileVisual::Helm,
        TileVisual::Open,
        TileVisual::Stairs,
        TileVisual::LadderUp,
        TileVisual::LadderDown,
        TileVisual::LadderBoth,
        TileVisual::CableRiser,
        TileVisual::Roof,
    ];

    /// The asset file name for this visual.
    pub fn file_name(self) -> &'static str {
        match self {
            TileVisual::Wall => "wall.png",
            TileVisual::Floor => "floor.png",
            TileVisual::DoorClosed => "door_closed.png",
            TileVisual::DoorOpen => "door_open.png",
            TileVisual::AirlockSealed => "airlock_sealed.png",
            TileVisual::AirlockOpen => "airlock_open.png",
            TileVisual::Machine => "machine.png",
            TileVisual::MachineOff => "machine_off.png",
            TileVisual::Storage => "storage.png",
            TileVisual::Cable => "cable.png",
            TileVisual::Ground => "ground.png",
            TileVisual::Space => "space.png",
            TileVisual::Subfloor => "subfloor.png",
            TileVisual::Lamp => "lamp.png",
            TileVisual::Helm => "helm.png",
            TileVisual::Open => "open.png",
            TileVisual::Stairs => "stairs.png",
            TileVisual::LadderUp => "ladder_up.png",
            TileVisual::LadderDown => "ladder_down.png",
            TileVisual::LadderBoth => "ladder_both.png",
            TileVisual::CableRiser => "cable_riser.png",
            TileVisual::Roof => "roof.png",
        }
    }

    /// The tile kind this visual draws, whose definition says how it uses
    /// headings. A roof draws no kind (and has no heading).
    pub const fn kind(self) -> Option<TileKind> {
        Some(match self {
            TileVisual::Wall => TileKind::Wall,
            TileVisual::Floor => TileKind::Floor,
            TileVisual::DoorClosed | TileVisual::DoorOpen => TileKind::Door,
            TileVisual::AirlockSealed | TileVisual::AirlockOpen => TileKind::Airlock,
            TileVisual::Machine | TileVisual::MachineOff => TileKind::Machine,
            TileVisual::Storage => TileKind::Storage,
            TileVisual::Cable => TileKind::Cable,
            TileVisual::Ground => TileKind::Ground,
            TileVisual::Space => TileKind::Space,
            TileVisual::Subfloor => TileKind::Subfloor,
            TileVisual::Lamp => TileKind::Lamp,
            TileVisual::Helm => TileKind::Helm,
            TileVisual::Open => TileKind::Open,
            TileVisual::Stairs => TileKind::Stairs,
            TileVisual::LadderUp | TileVisual::LadderDown | TileVisual::LadderBoth => {
                TileKind::Ladder
            }
            TileVisual::CableRiser => TileKind::CableRiser,
            TileVisual::Roof => return None,
        })
    }

    /// Index into a per-visual array, matching [`ALL`].
    pub const fn index(self) -> usize {
        match self {
            TileVisual::Wall => 0,
            TileVisual::Floor => 1,
            TileVisual::DoorClosed => 2,
            TileVisual::DoorOpen => 3,
            TileVisual::AirlockSealed => 4,
            TileVisual::AirlockOpen => 5,
            TileVisual::Machine => 6,
            TileVisual::MachineOff => 7,
            TileVisual::Storage => 8,
            TileVisual::Cable => 9,
            TileVisual::Ground => 10,
            TileVisual::Space => 11,
            TileVisual::Subfloor => 12,
            TileVisual::Lamp => 13,
            TileVisual::Helm => 14,
            TileVisual::Open => 15,
            TileVisual::Stairs => 16,
            TileVisual::LadderUp => 17,
            TileVisual::LadderDown => 18,
            TileVisual::LadderBoth => 19,
            TileVisual::CableRiser => 20,
            TileVisual::Roof => 21,
        }
    }
}

/// Pick the visual for a tile kind and optional state.
///
/// A door with no state counts as closed; an airlock with no state counts as
/// sealed — matching the previous style-selection rules. A ladder is its
/// bottom end here; [`ladder_visual`] picks its look by what it joins.
pub fn tile_visual(kind: TileKind, state: Option<TileState>) -> TileVisual {
    match (kind, state) {
        (TileKind::Door, Some(TileState::Door { open: true })) => TileVisual::DoorOpen,
        (TileKind::Door, _) => TileVisual::DoorClosed,
        (TileKind::Airlock, Some(TileState::Airlock { sealed: false })) => TileVisual::AirlockOpen,
        (TileKind::Airlock, _) => TileVisual::AirlockSealed,
        (TileKind::Wall, _) => TileVisual::Wall,
        (TileKind::Floor, _) => TileVisual::Floor,
        (TileKind::Machine, _) => TileVisual::Machine,
        (TileKind::Storage, _) => TileVisual::Storage,
        (TileKind::Cable, _) => TileVisual::Cable,
        (TileKind::Ground, _) => TileVisual::Ground,
        (TileKind::Space, _) => TileVisual::Space,
        (TileKind::Subfloor, _) => TileVisual::Subfloor,
        (TileKind::Lamp, _) => TileVisual::Lamp,
        (TileKind::Helm, _) => TileVisual::Helm,
        (TileKind::Open, _) => TileVisual::Open,
        (TileKind::Stairs, _) => TileVisual::Stairs,
        (TileKind::Ladder, _) => TileVisual::LadderUp,
        (TileKind::CableRiser, _) => TileVisual::CableRiser,
    }
}

/// The visual of a ladder drawn as `look`.
pub const fn ladder_visual(look: LadderLook) -> TileVisual {
    match look {
        LadderLook::Up => TileVisual::LadderUp,
        LadderLook::Down => TileVisual::LadderDown,
        LadderLook::Both => TileVisual::LadderBoth,
    }
}
