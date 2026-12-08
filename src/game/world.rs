//! Tile map, grid geometry, and core spatial components.
//!
//! Pure simulation data: no rendering, no external input libraries, no delta
//! time (AGENTS.md Rule #1 and #2). Coordinates are row-major `u16` pairs.

pub use crate::game::heading::Heading;
use serde::{Deserialize, Serialize};

/// Kind of tile occupying a grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileKind {
    /// Blocks movement (`is_blocked` returns true).
    Wall,
    /// Walkable.
    Floor,
    /// Door: blocks movement when closed, walkable when open. State stored in
    /// `TileState` (open/closed).
    Door,
    /// Airlock: blocks movement when sealed, walkable when open. State stored
    /// in `TileState` (sealed/open).
    Airlock,
    /// Machine: generic machinery slot. Not inherently blocking.
    Machine,
    /// Storage: item container. Not inherently blocking.
    Storage,
    /// Cable: power grid connection. Not blocking.
    Cable,
    /// Ground: the natural surface under a floor. Walkable.
    Ground,
    /// Space: the void outside a station. Blocks movement.
    Space,
    /// Subfloor: a structural layer under a floor. Walkable.
    Subfloor,
    /// Lamp: a powered light source. Walkable and holds air, like Machine.
    /// Built on Floor; deconstructs to Floor.
    Lamp,
    /// Helm: the console a pilot stands at to fly the grid it is on.
    /// Walkable and holds air, like Machine. Built on Floor; deconstructs to
    /// Floor.
    Helm,
    /// Open: no floor, so the level below shows through. The bare tile of
    /// any level above a grid's lowest, the way Space is the bare tile in
    /// space. Not blocking and holds air; what passes down through it is in
    /// its definition's `vertical` rules.
    Open,
    /// Stairs: climb one level within the tile. Their heading is the uphill
    /// direction: stepping off them that way lands on the level above (see
    /// `crate::game::vertical`). Walkable and holds air. Built on Floor;
    /// deconstructs to Floor.
    Stairs,
    /// Ladder: climbed up or down to a ladder on the same tile of the level
    /// above or below. Its top end is a hatch that holds you up. Walkable
    /// and holds air. Built on Floor; deconstructs to Floor.
    Ladder,
    /// Cable riser: carries power to a riser on the same tile of the level
    /// above or below. Cables meet it like a machine. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    CableRiser,
}

impl TileKind {
    /// Every tile kind, in declaration order.
    pub const ALL: [TileKind; 16] = [
        TileKind::Wall,
        TileKind::Floor,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::Machine,
        TileKind::Storage,
        TileKind::Cable,
        TileKind::Ground,
        TileKind::Space,
        TileKind::Subfloor,
        TileKind::Lamp,
        TileKind::Helm,
        TileKind::Open,
        TileKind::Stairs,
        TileKind::Ladder,
        TileKind::CableRiser,
    ];
}

/// What lies underneath every tile on a map-wide basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Underlay {
    /// Solid ground underneath the floor.
    #[default]
    Ground,
    /// Open space underneath the floor (e.g. a station in orbit).
    Space,
    /// The level below, seen through: the underlay of a level above a
    /// grid's lowest. Taking up its floor leaves an Open tile.
    Open,
}

/// Per-tile dynamic state for doors, airlocks, and machines.
///
/// Only doors, airlocks, and machines have state; other tile kinds ignore it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileState {
    /// Door state: `true` = open (walkable), `false` = closed (blocking).
    Door { open: bool },
    /// Airlock state: `true` = sealed (blocking), `false` = open (walkable).
    Airlock { sealed: bool },
    /// Machine state: `true` = on (can receive power), `false` = off.
    ///
    /// A `Machine` tile with no `TileState` counts as on.
    Machine { on: bool },
}

impl TileState {
    /// Returns the tile kind this state belongs to.
    pub fn kind(&self) -> TileKind {
        match self {
            TileState::Door { .. } => TileKind::Door,
            TileState::Airlock { .. } => TileKind::Airlock,
            TileState::Machine { .. } => TileKind::Machine,
        }
    }

    /// Returns true if this state blocks movement.
    pub fn blocks_movement(&self) -> bool {
        match self {
            TileState::Door { open } => !open,
            TileState::Airlock { sealed } => *sealed,
            TileState::Machine { .. } => false,
        }
    }
}

/// Fixed-size, row-major tile grid. Width/height fixed at construction.
pub struct TileMap {
    width: u16,
    height: u16,
    tiles: Vec<TileKind>,
    /// Dynamic state for doors and airlocks, keyed by (y * width + x).
    states: Vec<Option<TileState>>,
    /// What lies underneath every tile on this map: Ground or Space.
    underlay: Underlay,
    /// One bool per tile (row-major, `width * height` long): whether a
    /// subfloor lies under that tile.
    subfloor: Vec<bool>,
    /// Headings of the tiles that are not at the default (south), keyed by
    /// `(x, y)`. Sparse: most tiles have no heading and store nothing.
    headings: std::collections::BTreeMap<(u16, u16), Heading>,
    /// Incremented whenever a tile or its state changes, so consumers (e.g.
    /// the power system) can avoid rescanning an unchanged grid.
    generation: u64,
}

impl TileMap {
    /// Fixed dimensions for Phase 1 test rooms: 10x10.
    pub const TEST_ROOM_WIDTH: u16 = 10;
    pub const TEST_ROOM_HEIGHT: u16 = 10;

    /// Demo scene room dimensions: 180x180 for showcasing more entities and camera movement.
    pub const DEMO_ROOM_WIDTH: u16 = 180;
    pub const DEMO_ROOM_HEIGHT: u16 = 180;

    /// Build a map of the given size, every cell initialized to `fill`.
    ///
    /// Defaults to underlay `Ground` and no subfloor anywhere.
    ///
    /// Assumption: `width * height` fits in `usize` (guaranteed for `u16`
    /// dimensions on all supported targets).
    pub fn filled(width: u16, height: u16, fill: TileKind) -> Self {
        let size = usize::from(width) * usize::from(height);
        Self {
            width,
            height,
            tiles: vec![fill; size],
            states: vec![None; size],
            underlay: Underlay::Ground,
            subfloor: vec![false; size],
            headings: std::collections::BTreeMap::new(),
            generation: 0,
        }
    }

    /// Build a floor-filled map of the given size.
    ///
    /// Defaults to underlay `Ground` and no subfloor anywhere.
    pub fn new(width: u16, height: u16) -> Self {
        Self::filled(width, height, TileKind::Floor)
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the width as `u32` for use at the render/viewport boundary,
    /// where dimensions are `u32`.
    pub fn width_u32(&self) -> u32 {
        u32::from(self.width)
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    /// Generation counter: incremented whenever a tile or its state changes.
    /// Consumers can use this to avoid rescanning an unchanged grid.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// What lies underneath every tile on this map: `Ground` or `Space`.
    pub fn underlay(&self) -> Underlay {
        self.underlay
    }

    /// Sets the map-wide underlay.
    pub fn set_underlay(&mut self, underlay: Underlay) {
        self.underlay = underlay;
    }

    /// Returns whether a subfloor lies under tile `(x, y)`.
    ///
    /// Out-of-bounds reads return `false`.
    pub fn has_subfloor(&self, x: u16, y: u16) -> bool {
        if self.in_bounds(x, y) {
            self.subfloor[self.index(x, y)]
        } else {
            false
        }
    }

    /// Sets the subfloor flag for tile `(x, y)`.
    ///
    /// Returns `Err` out of bounds, like [`TileMap::set_tile`]. Changing the
    /// flag bumps [`generation`].
    pub fn set_subfloor(&mut self, x: u16, y: u16, value: bool) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_subfloor out of bounds");
        }
        let idx = self.index(x, y);
        self.subfloor[idx] = value;
        self.generation += 1;
        Ok(())
    }

    /// Returns the height as `u32` for use at the render/viewport boundary,
    /// where dimensions are `u32`.
    pub fn height_u32(&self) -> u32 {
        u32::from(self.height)
    }

    /// True when `(x, y)` lies inside the grid.
    pub fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        // Row-major layout: y * width + x.
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<TileKind> {
        if self.in_bounds(x, y) {
            Some(self.tiles[self.index(x, y)])
        } else {
            None
        }
    }

    /// Get the dynamic state for a tile, if any.
    pub fn state(&self, x: u16, y: u16) -> Option<TileState> {
        if self.in_bounds(x, y) {
            self.states[self.index(x, y)]
        } else {
            None
        }
    }

    /// Row-major tiles slice and per-cell state slice (same length), for
    /// full-grid scans where bounds are already known.
    pub(crate) fn cells(&self) -> (&[TileKind], &[Option<TileState>]) {
        (&self.tiles, &self.states)
    }

    /// Open the door at (x, y) if it is a closed door. Returns `true` when
    /// it opened one: a step into a closed door opens it instead of moving.
    pub fn open_closed_door(&mut self, x: u16, y: u16) -> bool {
        let closed = matches!(
            (self.tile(x, y), self.state(x, y)),
            (Some(TileKind::Door), Some(TileState::Door { open: false }))
        );
        closed && self.set_state(x, y, TileState::Door { open: true }).is_ok()
    }

    /// Close the door at (x, y) if it is a door; any other tile is left as
    /// it is. Returns `true` when it closed one.
    pub fn close_door(&mut self, x: u16, y: u16) -> bool {
        self.tile(x, y) == Some(TileKind::Door)
            && self
                .set_state(x, y, TileState::Door { open: false })
                .is_ok()
    }

    /// Set the dynamic state for a tile.
    pub fn set_state(&mut self, x: u16, y: u16, state: TileState) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_state out of bounds");
        }
        let idx = self.index(x, y);
        self.states[idx] = Some(state);
        self.generation += 1;
        Ok(())
    }

    /// Set the tile at (x, y) to `kind`. Returns `Err` if out of bounds.
    ///
    /// Setting a Door or Airlock initializes its state if not already present.
    /// Setting any other kind removes the state. Changing the kind resets
    /// the tile's heading to the default: the heading belonged to the old
    /// thing.
    pub fn set_tile(&mut self, x: u16, y: u16, kind: TileKind) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_tile out of bounds");
        }
        let idx = self.index(x, y);
        if self.tiles[idx] != kind {
            self.headings.remove(&(x, y));
        }
        self.tiles[idx] = kind;

        // A kind with a state keeps a state of its own sort it already has
        // (a door stays open), else starts in its initial state; other
        // kinds have none.
        self.states[idx] = initial_state(kind).map(|start| match self.states[idx] {
            Some(old) if std::mem::discriminant(&old) == std::mem::discriminant(&start) => old,
            _ => start,
        });

        self.generation += 1;

        Ok(())
    }

    /// The heading of the tile at `(x, y)`: the default (south) unless one
    /// was set.
    pub fn heading(&self, x: u16, y: u16) -> Heading {
        self.headings.get(&(x, y)).copied().unwrap_or_default()
    }

    /// Set the heading of the tile at `(x, y)`. The default (south) is
    /// stored as nothing. Returns `Err` if out of bounds.
    pub fn set_heading(&mut self, x: u16, y: u16, heading: Heading) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_heading out of bounds");
        }
        let changed = if heading == Heading::default() {
            self.headings.remove(&(x, y)).is_some()
        } else {
            self.headings.insert((x, y), heading) != Some(heading)
        };
        if changed {
            self.generation += 1;
        }
        Ok(())
    }

    /// Every tile not at the default heading, by `(x, y)`.
    pub fn headings(&self) -> &std::collections::BTreeMap<(u16, u16), Heading> {
        &self.headings
    }

    /// A tile blocks movement if it is out of bounds or [`blocks_movement`]
    /// says its kind in its state does.
    pub fn is_blocked(&self, x: u16, y: u16) -> bool {
        self.tile(x, y)
            .is_none_or(|kind| blocks_movement(kind, self.state(x, y)))
    }

    /// Convenience wrapper: a tile blocks movement if it is out of bounds or
    /// a blocking tile kind, assuming all doors are closed and all airlocks
    /// are sealed (conservative default).
    pub fn is_blocked_default(&self, x: u16, y: u16) -> bool {
        self.is_blocked(x, y)
    }
}

/// The state a tile of `kind` starts in when set: a door closed, an airlock
/// sealed. `None` for kinds without one.
pub fn initial_state(kind: TileKind) -> Option<TileState> {
    match kind {
        TileKind::Door => Some(TileState::Door { open: false }),
        TileKind::Airlock => Some(TileState::Airlock { sealed: true }),
        _ => None,
    }
}

/// Whether a tile of `kind` in `state` blocks movement: a wall and space
/// always, a door or airlock while closed (or with no state), nothing else.
pub fn blocks_movement(kind: TileKind, state: Option<TileState>) -> bool {
    match kind {
        TileKind::Wall | TileKind::Space => true,
        TileKind::Door | TileKind::Airlock => state.is_none_or(|s| s.blocks_movement()),
        _ => false,
    }
}

/// Convert a discriminant byte back to a `TileKind`.
///
/// Used for save/load and hashing to convert tile discriminants to `TileKind`.
pub fn discriminant_to_tile(byte: u8) -> Result<TileKind, &'static str> {
    match byte {
        0 => Ok(TileKind::Wall),
        1 => Ok(TileKind::Floor),
        2 => Ok(TileKind::Door),
        3 => Ok(TileKind::Airlock),
        4 => Ok(TileKind::Machine),
        5 => Ok(TileKind::Storage),
        6 => Ok(TileKind::Cable),
        7 => Ok(TileKind::Ground),
        8 => Ok(TileKind::Space),
        9 => Ok(TileKind::Subfloor),
        10 => Ok(TileKind::Lamp),
        11 => Ok(TileKind::Helm),
        12 => Ok(TileKind::Open),
        13 => Ok(TileKind::Stairs),
        14 => Ok(TileKind::Ladder),
        15 => Ok(TileKind::CableRiser),
        _ => Err("invalid tile discriminant"),
    }
}

/// Convert a `TileKind` to its on-disk discriminant.
///
/// Used for save/load and hashing to convert `TileKind` to a discriminant.
pub fn tile_to_discriminant(kind: TileKind) -> u8 {
    match kind {
        TileKind::Wall => 0,
        TileKind::Floor => 1,
        TileKind::Door => 2,
        TileKind::Airlock => 3,
        TileKind::Machine => 4,
        TileKind::Storage => 5,
        TileKind::Cable => 6,
        TileKind::Ground => 7,
        TileKind::Space => 8,
        TileKind::Subfloor => 9,
        TileKind::Lamp => 10,
        TileKind::Helm => 11,
        TileKind::Open => 12,
        TileKind::Stairs => 13,
        TileKind::Ladder => 14,
        TileKind::CableRiser => 15,
    }
}

/// Where an entity stands: a whole tile on one grid.
///
/// `x` and `y` are local to `grid`: a crew member aboard a moving ship keeps
/// the same position while the ship's transform changes. Two positions are
/// on the same tile only when the grid matches too.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Default,
    bevy_ecs::component::Component,
    Serialize,
    Deserialize,
)]
pub struct Position {
    /// The grid (station or ship) the entity is on.
    pub grid: crate::game::grid::GridId,
    /// Tile column on that grid.
    pub x: u16,
    /// Tile row on that grid.
    pub y: u16,
    /// The grid's level (see [`crate::game::level`]): 0 is its base level,
    /// and levels below it are negative.
    pub z: i16,
}

impl Position {
    /// Tile `(x, y)` of level `z` of `grid`.
    pub const fn new(grid: crate::game::grid::GridId, x: u16, y: u16, z: i16) -> Self {
        Position { grid, x, y, z }
    }

    /// Tile `(x, y)` of the primary grid's level 0.
    pub const fn primary(x: u16, y: u16) -> Self {
        Position::new(crate::game::grid::GridId::PRIMARY, x, y, 0)
    }

    /// Tile `(x, y)` on the same grid and level as this position.
    pub const fn with_xy(&self, x: u16, y: u16) -> Self {
        Position::new(self.grid, x, y, self.z)
    }

    /// The tile coordinates, without the grid.
    pub const fn xy(&self) -> (u16, u16) {
        (self.x, self.y)
    }

    /// The tile one step along `facing` on the same grid, or `None` when
    /// that would leave the `u16` coordinate range.
    pub fn faced(&self, facing: Heading) -> Option<(u16, u16)> {
        let x = u16::try_from(i32::from(self.x) + i32::from(facing.dx())).ok()?;
        let y = u16::try_from(i32::from(self.y) + i32::from(facing.dy())).ok()?;
        Some((x, y))
    }
}

/// Stable entity identifier used by the save/load system to track entities
/// across save/load cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, bevy_ecs::component::Component)]
pub struct PersistId(pub u64);

/// The player is working on the construction site at this position (its
/// grid and level included: work goes on only while the player faces it
/// from that level).
///
/// Present on the player entity while `Interact` is being used on a faced
/// site. Progress lives on the `ConstructionSite` component; this component
/// only records *where* the player is working so a `Move` can interrupt it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct WorkingOn(pub Position);

/// Crew movement: remaining path steps; the next step is at index 0.
/// An empty `Path` means the crew member is idle.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct Path(pub Vec<Position>);

/// Crew movement speed: number of ticks between steps. Crew default is 3.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct MoveSpeed {
    pub ticks_per_step: u16,
}

/// Ticks remaining until the crew member's next step is allowed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct StepCooldown(pub u16);

/// A door this crew member opened and must close once past, with its grid
/// and level: the crew member may be on another level by then (down the
/// stairs whose landing is the door).
/// `None` means the crew member has no open door to close.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct OpenedDoor(pub Option<Position>);

/// Crew role: determines home/work spots and shift behavior.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct CrewRole(pub crate::game::routine::CrewRole);

/// Crew shift routine state.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct Routine {
    /// Index into the routine table.
    pub def_index: u8,
    /// Current phase: Home or Work.
    pub phase: crate::game::routine::Phase,
    /// Ticks left in the current phase before flipping.
    pub phase_ticks_left: u32,
    /// Ticks left idling at the current spot before wandering.
    pub idle_ticks_left: u32,
    /// Ticks left before replanning after a failed path search.
    pub replan_ticks_left: u32,
}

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
    /// Pick up `count` items of the entity with `PersistId` `item` from the
    /// player's tile. `count == 0` or a missing/wrong id does nothing.
    PickUp { item: u64, count: u16 },
    /// Drop `count` items from the given inventory slot.
    /// `count >= stack_count` drops the whole stack; `count == 0` does nothing.
    Drop { slot: u8, count: u16 },
    /// Place a construction site for `action` on the tile at player position
    /// + facing. Consumed by `place_site_system`.
    PlaceSite {
        action: crate::game::construction::SiteAction,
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
    /// another grid, which becomes its parent: the helm menu's Dock.
    /// Consumed by `dock_system`.
    Dock,
    /// Undock the grid the player is piloting from its parent: the helm
    /// menu's Undock. Consumed by `dock_system`.
    Undock,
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
}

/// The player is at a helm, flying its grid.
///
/// Added by `Interact` on a faced helm on the player's own grid; removed
/// by `LeaveHelm`, by any `Move`, by boarding another grid, and by
/// `flight_system` when the helm tile is no longer a helm. The controls
/// hold from one `PlayerCommand::Helm` to the next.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct Piloting {
    /// The grid being flown: the player's own.
    pub grid: crate::game::grid::GridId,
    /// The level of that grid the helm is on.
    pub z: i16,
    /// The helm tile, in that grid's coordinates.
    pub helm: (u16, u16),
    /// -1, 0 or 1: reverse, coast or forward thrust.
    pub forward: i8,
    /// -1, 0 or 1: slide left, hold or slide right.
    pub strafe: i8,
    /// -1, 0 or 1: turn anticlockwise, hold or turn clockwise.
    pub turn: i8,
}

impl Piloting {
    /// At the helm `helm` on level `z` of `grid`, every control at rest.
    pub fn new(grid: crate::game::grid::GridId, z: i16, helm: (u16, u16)) -> Self {
        Piloting {
            grid,
            z,
            helm,
            forward: 0,
            strafe: 0,
            turn: 0,
        }
    }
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

/// An item that can exist in the world or in an inventory.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct Item {
    /// Item type identifier for data-driven lookups.
    pub item_type_id: u16,
    /// Stack count for stackable items.
    pub stack_count: u16,
    /// Maximum stack size for this item type.
    pub max_stack: u16,
}

impl Item {
    pub fn new(item_type_id: u16, stack_count: u16, max_stack: u16) -> Self {
        Self {
            item_type_id,
            stack_count: stack_count.min(max_stack),
            max_stack,
        }
    }

    pub fn can_stack_with(&self, other: &Item) -> bool {
        self.item_type_id == other.item_type_id
            && self.stack_count < self.max_stack
            && other.stack_count > 0
    }

    pub fn space_remaining(&self) -> u16 {
        self.max_stack.saturating_sub(self.stack_count)
    }
}

/// An inventory component that an entity can carry, with a fixed number of slots.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct Inventory {
    /// Number of inventory slots.
    pub capacity: usize,
    /// Items currently in the inventory, one per occupied slot.
    pub slots: Vec<Option<Item>>,
}

impl Inventory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            slots: vec![None; capacity],
        }
    }

    /// Returns the number of empty slots.
    pub fn empty_slot_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_none()).count()
    }

    /// Returns the first empty slot index, if any.
    pub fn first_empty_slot(&self) -> Option<usize> {
        self.slots.iter().position(|s| s.is_none())
    }

    /// Returns the first slot containing the given item type, if any.
    pub fn find_item(&self, item_type_id: u16) -> Option<usize> {
        self.slots.iter().position(|s| {
            s.as_ref()
                .is_some_and(|item| item.item_type_id == item_type_id)
        })
    }

    /// Adds an item to the inventory, stacking with existing items of the same
    /// type first, then placing any remainder in an empty slot.
    ///
    /// Returns `None` if the entire item was stored, or `Some(leftover)`
    /// containing the items that couldn't fit.
    pub fn add_item(&mut self, item: Item) -> Option<Item> {
        let mut remaining = item.stack_count;
        let item_type = item.item_type_id;
        let max_stack = item.max_stack;

        // 1. Top up existing stacks of the same item_type_id, in slot order
        for slot in self.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if let Some(existing) = slot {
                if existing.item_type_id == item_type && existing.stack_count < existing.max_stack {
                    let space = existing.space_remaining();
                    let add_amount = space.min(remaining);
                    existing.stack_count += add_amount;
                    remaining -= add_amount;
                }
            }
        }

        // 2. Put any remainder into the first empty slot
        if remaining > 0 {
            if let Some(slot_idx) = self.first_empty_slot() {
                let add_amount = remaining.min(max_stack);
                self.slots[slot_idx] = Some(Item::new(item_type, add_amount, max_stack));
                remaining -= add_amount;
            }
        }

        // 3. Return whatever is still left
        if remaining > 0 {
            Some(Item::new(item_type, remaining, max_stack))
        } else {
            None
        }
    }

    /// Removes all items of the given type from the inventory, returning them.
    pub fn remove_items(&mut self, item_type_id: u16) -> Vec<Item> {
        let mut removed = Vec::new();
        for slot in self.slots.iter_mut() {
            if let Some(item) = slot.take() {
                if item.item_type_id == item_type_id {
                    removed.push(item);
                } else {
                    *slot = Some(item);
                }
            }
        }
        removed
    }

    /// Returns the total free room for `item_type_id` (`max_stack` cap):
    /// free space in existing stacks of that type, plus `max_stack` for each
    /// empty slot. Saturates at `u16::MAX`.
    pub fn space_for(&self, item_type_id: u16, max_stack: u16) -> u16 {
        let mut space: u32 = 0;
        for slot in &self.slots {
            match slot {
                Some(item) if item.item_type_id == item_type_id => {
                    space += item.space_remaining() as u32;
                }
                None => {
                    space += max_stack as u32;
                }
                _ => {}
            }
            if space >= u16::MAX as u32 {
                return u16::MAX;
            }
        }
        space as u16
    }
}

/// A decoration entity (e.g., reactor) that has a visual representation
/// but no gameplay mechanics beyond rendering.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct Decoration {
    /// Decoration kind identifier (1 = reactor).
    pub kind: u16,
}

/// An inventory container component for world-placed containers like crates.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct ItemContainer {
    /// The inventory component for this container.
    pub inventory: Inventory,
}

impl ItemContainer {
    pub fn new(capacity: usize) -> Self {
        Self {
            inventory: Inventory::new(capacity),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_bounds_respects_edges() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(map.in_bounds(0, 0));
        assert!(map.in_bounds(3, 2));
        assert!(!map.in_bounds(4, 2));
        assert!(!map.in_bounds(3, 3));
        assert!(!map.in_bounds(0, 5));
    }

    #[test]
    fn out_of_bounds_is_blocked() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(map.is_blocked(4, 0));
        assert!(map.is_blocked(0, 3));
        assert!(!map.is_blocked(1, 1));
    }

    #[test]
    fn wall_is_blocked_floor_is_not() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        let _ = map.set_tile(2, 1, TileKind::Wall);
        assert!(map.is_blocked(2, 1));
        assert!(!map.is_blocked(1, 1));
    }

    #[test]
    fn row_major_layout() {
        let mut map = TileMap::filled(3, 2, TileKind::Floor);
        let _ = map.set_tile(2, 1, TileKind::Wall);
        assert_eq!(map.tile(2, 1), Some(TileKind::Wall));
        assert_eq!(map.tile(1, 0), Some(TileKind::Floor));
    }

    #[test]
    fn door_blocks_when_closed() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Door).unwrap();
        assert!(map.is_blocked(2, 1));
    }

    #[test]
    fn door_allows_when_open() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Door).unwrap();
        map.set_state(2, 1, TileState::Door { open: true }).unwrap();
        assert!(!map.is_blocked(2, 1));
    }

    #[test]
    fn airlock_blocks_when_sealed() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Airlock).unwrap();
        assert!(map.is_blocked(2, 1));
    }

    #[test]
    fn airlock_allows_when_unsealed() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Airlock).unwrap();
        map.set_state(2, 1, TileState::Airlock { sealed: false })
            .unwrap();
        assert!(!map.is_blocked(2, 1));
    }

    #[test]
    fn set_tile_door_initializes_state() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Door).unwrap();
        assert_eq!(map.state(2, 1), Some(TileState::Door { open: false }));
    }

    #[test]
    fn set_tile_airlock_initializes_state() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Airlock).unwrap();
        assert_eq!(map.state(2, 1), Some(TileState::Airlock { sealed: true }));
    }

    #[test]
    fn tile_headings_are_sparse_and_default_to_south() {
        let mut map = TileMap::filled(4, 3, TileKind::Machine);
        assert_eq!(map.heading(1, 1), Heading::S);
        map.set_heading(1, 1, Heading::W).unwrap();
        assert_eq!(map.heading(1, 1), Heading::W);
        assert_eq!(map.headings().len(), 1);
        map.set_heading(1, 1, Heading::S).unwrap();
        assert!(map.headings().is_empty(), "south is stored as nothing");
        assert!(map.set_heading(9, 9, Heading::N).is_err());
    }

    #[test]
    fn changing_a_tile_resets_its_heading() {
        let mut map = TileMap::filled(4, 3, TileKind::Machine);
        map.set_heading(2, 1, Heading::E).unwrap();
        map.set_tile(2, 1, TileKind::Machine).unwrap();
        assert_eq!(map.heading(2, 1), Heading::E, "same kind keeps it");
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        assert_eq!(map.heading(2, 1), Heading::S);
        assert!(map.headings().is_empty());
    }

    #[test]
    fn set_tile_other_clears_state() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, TileKind::Door).unwrap();
        map.set_state(2, 1, TileState::Door { open: true }).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        assert_eq!(map.state(2, 1), None);
    }

    #[test]
    fn inventory_new_has_capacity() {
        let inv = Inventory::new(5);
        assert_eq!(inv.capacity, 5);
        assert_eq!(inv.empty_slot_count(), 5);
        assert_eq!(inv.first_empty_slot(), Some(0));
    }

    #[test]
    fn inventory_add_item_fills_empty_slot() {
        let mut inv = Inventory::new(3);
        let item = Item::new(1, 1, 10);
        assert!(inv.add_item(item).is_none());
        assert_eq!(inv.empty_slot_count(), 2);
        assert_eq!(inv.first_empty_slot(), Some(1));
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 1);
    }

    #[test]
    fn inventory_add_item_stacks_with_existing() {
        let mut inv = Inventory::new(3);
        let item1 = Item::new(1, 5, 10);
        assert!(inv.add_item(item1).is_none());

        let item2 = Item::new(1, 3, 10);
        assert!(inv.add_item(item2).is_none());

        assert_eq!(inv.empty_slot_count(), 2);
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 8);
    }

    #[test]
    fn inventory_add_item_overflows_to_new_slot() {
        let mut inv = Inventory::new(2);
        let item1 = Item::new(1, 10, 10);
        assert!(inv.add_item(item1).is_none());

        let item2 = Item::new(1, 5, 10);
        assert!(inv.add_item(item2).is_none());

        assert_eq!(inv.empty_slot_count(), 0);
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
        assert_eq!(inv.slots[1].as_ref().unwrap().stack_count, 5);
    }

    #[test]
    fn inventory_add_item_tops_up_and_overflows_to_empty_slot() {
        let mut inv = Inventory::new(3);
        inv.add_item(Item::new(1, 8, 10));

        let item = Item::new(1, 4, 10);
        assert!(inv.add_item(item).is_none());

        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
        assert_eq!(inv.slots[1].as_ref().unwrap().stack_count, 2);
        assert_eq!(inv.empty_slot_count(), 1);
    }

    #[test]
    fn inventory_add_item_full_inventory_no_matching_stack_returns_leftover() {
        let mut inv = Inventory::new(2);
        inv.add_item(Item::new(1, 5, 10));
        inv.add_item(Item::new(2, 3, 10));

        let item = Item::new(3, 7, 10);
        let leftover = inv.add_item(item);
        assert!(leftover.is_some());
        assert_eq!(leftover.unwrap().stack_count, 7);
        assert_eq!(leftover.unwrap().item_type_id, 3);
    }

    #[test]
    fn inventory_add_item_partial_stack_returns_leftover() {
        let mut inv = Inventory::new(2);
        inv.add_item(Item::new(1, 7, 10));
        inv.add_item(Item::new(2, 5, 10));

        let item = Item::new(1, 5, 10);
        let leftover = inv.add_item(item);
        assert!(leftover.is_some());
        assert_eq!(leftover.unwrap().stack_count, 2);
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
    }

    #[test]
    fn inventory_remove_items_removes_all_matching() {
        let mut inv = Inventory::new(3);
        inv.add_item(Item::new(1, 5, 10));
        inv.add_item(Item::new(2, 3, 10));
        inv.add_item(Item::new(1, 2, 10));

        let removed = inv.remove_items(1);
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].stack_count, 7);

        assert_eq!(inv.slots.iter().filter(|s| s.is_some()).count(), 1);
        assert_eq!(inv.slots[1].as_ref().unwrap().item_type_id, 2);
    }

    #[test]
    fn item_container_new_has_inventory() {
        let container = ItemContainer::new(5);
        assert_eq!(container.inventory.capacity, 5);
        assert_eq!(container.inventory.empty_slot_count(), 5);
    }

    #[test]
    fn facing_default_is_down() {
        let f = Heading::default();
        assert_eq!(f, Heading::S);
    }

    #[test]
    fn facing_from_move_intent() {
        let intent = MoveIntent::right();
        let f = intent.heading();
        assert_eq!(f, Heading::E);
    }

    #[test]
    fn inventory_space_for_empty_inventory() {
        let inv = Inventory::new(4);
        // 4 empty slots × max_stack 10 = 40
        assert_eq!(inv.space_for(2, 10), 40);
    }

    #[test]
    fn inventory_space_for_partial_stack_and_full_slots() {
        let mut inv = Inventory::new(4);
        // Ration x7 in slot 0: 10 - 7 = 3 space left in that stack.
        inv.slots[0] = Some(Item::new(2, 7, 10));
        // Slots 1-3 full of wrenches (max_stack 1, different type): no ration space.
        inv.slots[1] = Some(Item::new(1, 1, 1));
        inv.slots[2] = Some(Item::new(1, 1, 1));
        inv.slots[3] = Some(Item::new(1, 1, 1));
        assert_eq!(inv.space_for(2, 10), 3);
    }

    #[test]
    fn inventory_space_for_saturates_at_u16_max() {
        let inv = Inventory::new(100);
        // 100 empty slots × max_stack u16::MAX saturates.
        assert_eq!(inv.space_for(1, u16::MAX), u16::MAX);
    }

    #[test]
    fn tile_kind_discriminants_round_trip() {
        let kinds = [
            TileKind::Wall,
            TileKind::Floor,
            TileKind::Door,
            TileKind::Airlock,
            TileKind::Machine,
            TileKind::Storage,
            TileKind::Cable,
            TileKind::Ground,
            TileKind::Space,
            TileKind::Subfloor,
            TileKind::Lamp,
            TileKind::Helm,
            TileKind::Open,
            TileKind::Stairs,
            TileKind::Ladder,
            TileKind::CableRiser,
        ];
        let expected: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        for (i, kind) in kinds.iter().enumerate() {
            assert_eq!(tile_to_discriminant(*kind), expected[i]);
            assert_eq!(discriminant_to_tile(expected[i]).unwrap(), *kind);
        }
        assert!(discriminant_to_tile(16).is_err());
        assert!(discriminant_to_tile(255).is_err());
    }

    #[test]
    fn tile_map_filled_defaults_to_ground_underlay_no_subfloor() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert_eq!(map.underlay(), Underlay::Ground);
        for y in 0..map.height() {
            for x in 0..map.width() {
                assert!(!map.has_subfloor(x, y));
            }
        }
        assert_eq!(map.generation(), 0);
    }

    #[test]
    fn tile_map_new_defaults_to_ground_underlay_no_subfloor() {
        let map = TileMap::new(4, 3);
        assert_eq!(map.underlay(), Underlay::Ground);
        assert_eq!(map.tile(0, 0), Some(TileKind::Floor));
        for y in 0..map.height() {
            for x in 0..map.width() {
                assert!(!map.has_subfloor(x, y));
            }
        }
    }

    #[test]
    fn set_subfloor_in_bounds_works_and_bumps_generation() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        let gen = map.generation();
        assert!(map.set_subfloor(2, 1, true).is_ok());
        assert!(map.has_subfloor(2, 1));
        assert!(!map.has_subfloor(2, 2));
        assert_eq!(map.generation(), gen + 1);
        let gen2 = map.generation();
        assert!(map.set_subfloor(2, 1, false).is_ok());
        assert!(!map.has_subfloor(2, 1));
        assert_eq!(map.generation(), gen2 + 1);
    }

    #[test]
    fn set_subfloor_out_of_bounds_returns_err_and_no_change() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        let gen = map.generation();
        assert!(map.set_subfloor(4, 0, true).is_err());
        assert!(map.set_subfloor(0, 3, true).is_err());
        assert!(map.set_subfloor(9, 9, true).is_err());
        assert!(!map.has_subfloor(4, 0));
        assert_eq!(map.generation(), gen);
    }

    #[test]
    fn has_subfloor_out_of_bounds_returns_false() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(!map.has_subfloor(4, 0));
        assert!(!map.has_subfloor(0, 3));
        assert!(!map.has_subfloor(9, 9));
    }

    #[test]
    fn space_is_blocked_ground_and_subfloor_are_not() {
        let mut map = TileMap::new(4, 3);
        // Underlay defaults to Ground; an untouched tile is Floor here.
        assert!(!map.is_blocked(1, 1));
        let _ = map.set_tile(1, 1, TileKind::Space);
        assert!(map.is_blocked(1, 1));
        let _ = map.set_tile(1, 1, TileKind::Ground);
        assert!(!map.is_blocked(1, 1));
        let _ = map.set_subfloor(1, 1, true);
        let _ = map.set_tile(1, 1, TileKind::Subfloor);
        assert!(!map.is_blocked(1, 1));
    }

    #[test]
    fn set_underlay_changes_underlay() {
        let mut map = TileMap::new(4, 3);
        assert_eq!(map.underlay(), Underlay::Ground);
        map.set_underlay(Underlay::Space);
        assert_eq!(map.underlay(), Underlay::Space);
        map.set_underlay(Underlay::Ground);
        assert_eq!(map.underlay(), Underlay::Ground);
    }
}
