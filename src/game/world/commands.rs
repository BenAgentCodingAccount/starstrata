//! Player commands (`PlayerCommand`) and the one-tile step a move makes
//! (`MoveIntent`).

use serde::{Deserialize, Serialize};

use crate::game::heading::Heading;
use crate::game::world::Position;

/// Player commands queued for execution on subsequent ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerCommand {
    /// Move the player by (dx, dy).
    Move(MoveIntent),
    /// Interact with the tile at player position + facing.
    Interact,
    /// Use the tile at player position + `(dx, dy)`, a left click: in reach
    /// only (see [`Heading::reaches`]), else nothing. Straight ahead it is
    /// `Interact`. Consumed by `interact_system`; an item pick-up in reach is
    /// `PickUp` instead.
    UseTile { dx: i8, dy: i8 },
    /// Pick up `count` items of the ground item with `PersistId` `item` in
    /// reach: into the active hand, the other hand, then worn storage
    /// (`equipment::rules::pick_up`). `count == 0` or a missing/wrong id
    /// does nothing.
    PickUp { item: u64, count: u16 },
    /// Drop `count` of the carried item with `PersistId` `item` at the
    /// player's feet. `count >= stack_count` drops the whole stack (a
    /// container with what is inside); `count == 0` does nothing.
    Drop { item: u64, count: u16 },
    /// Put `count` of the stack `item` (a `PersistId`) they carry down on the tile
    /// `(dx, dy)` from the player, in reach, at `spot` of it. Consumed by
    /// `spot_system`.
    Place {
        item: u64,
        count: u16,
        dx: i8,
        dy: i8,
        spot: crate::game::spots::Spot,
    },
    /// Move `count` of the carried item with `PersistId` `item` to `to`: a
    /// hand, a worn slot or a carried container (equip, unequip, store).
    MoveItem {
        item: u64,
        count: u16,
        to: crate::game::equipment::ItemPlace,
    },
    /// Make the other hand the active one.
    SwapHands,
    /// Place a construction site for `action` on the tile at player position
    /// + facing. Consumed by `place_site_system`.
    PlaceSite {
        action: crate::game::construction::SiteAction,
    },
    /// [`Self::PlaceSite`] for something that will face `facing`, however
    /// its builder stands. Consumed by `place_site_system`.
    PlaceTurned {
        action: crate::game::construction::SiteAction,
        facing: crate::game::heading::Heading,
    },
    /// [`Self::PlaceSite`] of `picks`, one for each thing it asks for
    /// ([`crate::game::defs::Defs::build_asks`]). Lacking some, it is planned
    /// instead. Consumed by `place_site_system`.
    PlaceMade {
        action: crate::game::construction::SiteAction,
        facing: Option<crate::game::heading::Heading>,
        picks: crate::game::building::Picks,
    },
    /// Cancel the construction site on the faced tile. Consumed by
    /// `cancel_site_system`.
    CancelSite,
    /// Turn the player in place to face `(dx, dy)`, one of the four unit
    /// directions, without moving. Consumed by `face_system`, which runs first
    /// each tick, so a turn doesn't use up the tick's move or action.
    Face { dx: i8, dy: i8 },
    /// Debug: move the player onto the next grid (in id order, wrapping),
    /// at the walkable tile nearest its centre, without walking across a
    /// dock. Consumed by `board_system`.
    DebugBoardNextGrid,
    /// Dock the grid the player is piloting to a free port in range on
    /// another grid, which becomes its parent: the helm's Dock.
    /// Consumed by `dock_system`.
    Dock,
    /// Undock the grid the player is piloting from its parent: the helm
    /// menu's Undock. Consumed by `dock_system`.
    Undock,
    /// Take the grid the player is piloting, and all docked to it, to sector
    /// `to`: the system map's Engage drive. Consumed by `transit_system`.
    Transit { to: crate::game::sector::SectorId },
    /// Switch the mining modules of the grid the player is piloting on or
    /// off: the helm's Mining. Consumed by `mining_system`.
    SetMining { on: bool },
    /// Have those modules mine whatever is in reach, or only what is marked:
    /// the helm's Auto-mine. Consumed by `mining_system`.
    SetAutoMine { on: bool },
    /// Mark the rock at `at` to be mined, or no longer, from a helm.
    /// Consumed by `mining_system`.
    MarkRock { at: super::Position, on: bool },
    /// Set the helm controls of the grid the player is piloting, each -1, 0
    /// or 1: `forward` (+1 thrusts towards the nose, local -y), `strafe` (+1
    /// slides right, local +x) and `turn` (+1 turns clockwise). They hold
    /// until the next `Helm`. Consumed by `flight_system`.
    Helm { forward: i8, strafe: i8, turn: i8 },
    /// Step away from the helm. Consumed by `flight_system`.
    LeaveHelm,
    /// Climb the ladder the player stands on: up (`PageUp`) or down
    /// (`PageDown`). Nothing when it joins no ladder that way. Consumed by
    /// `movement_system`.
    Climb { up: bool },
    /// Switch internals: breathe from the worn tank (on the back or in suit
    /// storage) through a worn breath mask, or back from the air around.
    /// Switching on without both does nothing. Consumed by `medical_system`.
    ToggleInternals,
    /// Shut (`sealed`) or open the visor of the suit helmet they wear. Open,
    /// they breathe the air round them and nothing keeps vacuum out.
    ToggleHelmetSeal { sealed: bool },
    /// Debug: take `amount` (hundredths of a point) of `kind`. Brute and
    /// burn land on `part`, a random part when `None`. Consumed by
    /// `medical_system`.
    DebugHurt {
        kind: crate::game::medical::DamageKind,
        part: Option<crate::game::medical::BodyPart>,
        amount: u16,
    },
    /// Debug: heal the player whole, back from the dead too. Consumed by
    /// `medical_system`.
    DebugHeal,
    /// Hang the carried blood bag or bottle `item` on the IV stand at
    /// offset `(dx, dy)` from you. Consumed by `medical_system`
    /// (`crate::game::medical::iv`).
    HangIv { item: u64, dx: i8, dy: i8 },
    /// Hook the person `patient` (lying beside a stand with something
    /// hung on it, within reach) up to the IV (`hook`), or unhook them.
    /// Consumed by `medical_system`.
    HookIv { patient: u64, hook: bool },
    /// Have the sleeper at offset `(dx, dy)` inject whoever lies in it
    /// with a dose of `reagent`. Consumed by `medical_system`
    /// (`crate::game::medical::sleeper`).
    SleeperInject {
        dx: i8,
        dy: i8,
        reagent: crate::game::medical::Reagent,
    },
    /// Do a surgery step on the person `patient` (lying within reach) with
    /// the item in your active hand: the first step of the operation
    /// `start`, or the next step of the one under way (`None`). Consumed
    /// by `medical_system` (`crate::game::medical::surgery`).
    Operate {
        patient: u64,
        start: Option<(
            crate::game::medical::OperationKind,
            crate::game::medical::Organ,
        )>,
    },
    /// Lie down (`down`) or get up. Consumed by `medical_system`
    /// (`crate::game::medical::lying`).
    Rest { down: bool },
    /// Take hold of the person or loose item with `PersistId` `target`
    /// beside you and pull it behind you; `None` lets go. Consumed by
    /// `movement_system` (`crate::game::pull`).
    Pull { target: Option<u64> },
    /// Throw the body or loose item `target`, in reach, into the space beside
    /// them ([`crate::game::remains::errand`]).
    ThrowOut { target: u64 },
    /// Treat `patient` (a `PersistId` within reach; yourself when `None`)
    /// with the carried item with `PersistId` `item`, aimed at body `part`
    /// (the target zone): a pill, a syringe's load, a medipen, wound care.
    /// It takes the item's time, which either of you moving breaks.
    /// Consumed by `medical_system`.
    Treat {
        item: u64,
        part: crate::game::medical::BodyPart,
        patient: Option<u64>,
    },
    /// Move reagents from the bottle or syringe `from` into `to`, as much
    /// as fits: draw a syringe from a bottle, or fill a bottle. Each is
    /// carried or in a container in reach. Consumed by `medical_system`.
    TransferReagents { from: u64, to: u64 },
    /// Fire the gun in the active hand at the point `(x, y)` of the
    /// player's grid's tile space, in 1/65536 tiles. Consumed by
    /// `gun_system` (`crate::game::guns`), as are the ones after it.
    Fire { x: i64, y: i64 },
    /// Use the gun in the active hand: raise it into both hands, or lower
    /// it to one.
    Wield,
    /// Load the carried `ammo` into the carried `into`: a magazine or cell
    /// into a gun, rounds into a magazine or a gun loaded loose. Consumed
    /// by `gun_system` (`crate::game::guns`), as are the next two.
    LoadAmmo { ammo: u64, into: u64 },
    /// Take the magazine, cell or rounds out of the carried `item`.
    Unload { item: u64 },
    /// Reload the gun or magazine in the active hand with the best
    /// ammunition carried.
    Reload,
    /// Load the fuelled object faced (the reactor) from the carried stack
    /// with `PersistId` `item`: as many whole items as fit
    /// (`crate::game::power::fuel`).
    Refuel { item: u64 },
    /// See to the refinery faced: load it from the carried stack with
    /// `PersistId` `item`, if any, and work at it
    /// (`crate::game::refining`).
    Refine { item: Option<u64> },
    /// See to the fabricator faced, the same way
    /// (`crate::game::fabricator`).
    Fabricate { item: Option<u64> },
    /// Put what it takes of the carried stack with `PersistId` `item` into
    /// the machine faced (`crate::game::stocking`).
    Stock { item: u64 },
    /// Fit one of the carried stack with `PersistId` `item` into the machine
    /// faced, or the site of one, in place of what is in its socket
    /// (`crate::game::crafting::parts`).
    Fit { item: u64 },
    /// Work at the sensor console faced (`crate::game::sensors`).
    ManSensors,
    /// See to the crops in the tray faced (`crate::game::farming`).
    Farm,
    /// Take `item` off the fallen person `from` within reach, or everything
    /// they have (`None`): both `PersistId`s. Consumed by `loot_system`
    /// (`crate::game::looting`).
    Loot { from: u64, item: Option<u64> },
    /// Spray the tile `dx`, `dy` off with a fire extinguisher they carry
    /// (`crate::game::fire::extinguish`).
    Spray { dx: i8, dy: i8 },
    /// Stick a carried breaching charge on the shut tile `at` beside them
    /// (across a dock too), and set it off. Consumed by
    /// `breach::breach_system`.
    PlantCharge { at: crate::game::world::Position },
    /// Hit the person `who` (a `PersistId`) beside them with what is in the
    /// active hand. Consumed by `melee::melee_system`.
    Strike { who: u64 },
    /// Talk the broken-down person `who` (a `PersistId`) beside them round.
    /// Only the possessed do. Consumed by `mood_system`
    /// (`crate::game::mood::talk`).
    TalkDown { who: u64 },
    /// Have the bunk at `at`, within reach, for their own. Consumed by
    /// `sleep_system` (`crate::game::sleep`).
    TakeBunk { at: Position },
    /// Play at the game or sit at the table at `at`, beside them. Consumed
    /// by `fun_system` (`crate::game::fun`).
    Play { at: Position },
    /// Work the morgue tray, incinerator or ejection chute at `at`, from its
    /// front. Consumed by `holder_system` (`crate::game::remains::holder`).
    Holder {
        at: Position,
        act: crate::game::remains::holder::HolderAct,
    },
    /// Push off the hull they hold on to outside, towards `(dx, dy)` of its
    /// grid (each -1, 0 or 1), and drift free. Consumed by `drift_system`
    /// (`crate::game::spacewalk`), as are the next two.
    PushOff { dx: i8, dy: i8 },
    /// Switch the suit's emergency thrusters on or off, adrift.
    ToggleSuitRcs { on: bool },
    /// Steer while adrift, each -1, 0 or 1: `thrust` towards where they
    /// head, `strafe` to their right, `turn` clockwise. One burn; nothing
    /// without a drive that works.
    SteerDrift { thrust: i8, strafe: i8, turn: i8 },
}

/// Queued request to move the player one tile, resolved on the next tick.
/// Buffered in `GameEngine`'s input buffer; one intent consumed per tick.
///
/// It holds a [`Heading`], so it is always exactly one step in one of the
/// four directions: a move that skips tiles (through a wall) or goes
/// diagonally can't be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveIntent(Heading);

impl MoveIntent {
    /// A step toward `heading`.
    pub const fn toward(heading: Heading) -> Self {
        Self(heading)
    }

    /// A step by `(dx, dy)`, when that is one of the four unit steps.
    pub const fn new(dx: i8, dy: i8) -> Option<Self> {
        match Heading::from_offset(dx, dy) {
            Some(heading) => Some(Self(heading)),
            None => None,
        }
    }

    pub const fn up() -> Self {
        Self(Heading::N)
    }

    pub const fn down() -> Self {
        Self(Heading::S)
    }

    pub const fn left() -> Self {
        Self(Heading::W)
    }

    pub const fn right() -> Self {
        Self(Heading::E)
    }

    /// The direction of the step.
    pub const fn heading(self) -> Heading {
        self.0
    }

    /// The step's x change: -1, 0 or 1.
    pub const fn dx(self) -> i8 {
        self.0.dx()
    }

    /// The step's y change: -1, 0 or 1.
    pub const fn dy(self) -> i8 {
        self.0.dy()
    }
}
