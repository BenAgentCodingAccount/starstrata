//! Mouse controls: what hovering, left clicking and right clicking a tile
//! do. See `docs/design/defs-and-mouse.md`.
//!
//! Pure presentation logic over [`TileLook`] (no window or font), so it is
//! tested in the default build. The graphics loop in `main` turns the
//! cursor into a tile, asks the engine to look at it and applies what
//! these functions decide.
//!
//! Reach: the player's own tile and the three in front (straight ahead and
//! the two front diagonals) are in reach of a click. Building and
//! deconstructing need the tile straight ahead, as with **B**.

use crate::game::defs::Use;
use crate::game::look::TileLook;
use crate::game::world::{Heading, PlayerCommand, TileState};
use crate::render::input::StarstrataInput;

/// The message shown when a clicked tile is out of reach.
pub const TOO_FAR: &str = "Too far";

/// Where the player stands and faces, for reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAt {
    /// Tile column on the view grid.
    pub x: u16,
    /// Tile row on the view grid.
    pub y: u16,
    /// Heading.
    pub facing: Heading,
}

/// Whether a tile is in reach, and if not, which way to turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// In reach now.
    InReach,
    /// Near, but the player must turn `(dx, dy)` first.
    Turn(i8, i8),
    /// Out of reach; `(dx, dy)` is the nearest of the four directions
    /// towards it, or `None` when the player already faces that way.
    TooFar(Option<(i8, i8)>),
}

/// How far a click reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// Own tile and the front cone (use, pick up).
    Cone,
    /// Only the tile straight ahead (build, deconstruct, cancel a site).
    Ahead,
}

/// The nearest of the four directions towards offset `(dx, dy)`: the longer
/// axis, horizontal on a tie. `None` for `(0, 0)`.
pub fn toward(dx: i32, dy: i32) -> Option<(i8, i8)> {
    if (dx, dy) == (0, 0) {
        None
    } else if dx.abs() >= dy.abs() {
        Some((dx.signum() as i8, 0))
    } else {
        Some((0, dy.signum() as i8))
    }
}

/// Whether tile `(x, y)` is in reach of a player at `p`.
pub fn reach(p: PlayerAt, x: u16, y: u16, span: Span) -> Reach {
    let dx = i32::from(x) - i32::from(p.x);
    let dy = i32::from(y) - i32::from(p.y);
    let facing = p.facing.offset();
    let turn_to = |dir: Option<(i8, i8)>| dir.filter(|d| *d != facing);
    let near = dx.abs() <= 1 && dy.abs() <= 1;
    match span {
        Span::Cone if near => {
            if p.facing.reaches(dx as i8, dy as i8) {
                Reach::InReach
            } else {
                // Heading along either axis of the offset brings it into
                // the cone; prefer the horizontal one.
                let (tx, ty) = toward(dx, dy).expect("not the own tile");
                Reach::Turn(tx, ty)
            }
        }
        Span::Ahead if near && (dx == 0) != (dy == 0) => {
            let dir = (dx as i8, dy as i8);
            if dir == facing {
                Reach::InReach
            } else {
                Reach::Turn(dir.0, dir.1)
            }
        }
        _ => Reach::TooFar(turn_to(toward(dx, dy))),
    }
}

/// What a click asks the game loop to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickEffect {
    /// Nothing.
    None,
    /// Enqueue these commands in order, and show `message` if any.
    Enqueue {
        commands: Vec<PlayerCommand>,
        message: Option<&'static str>,
    },
    /// Open a look window (detailed look or crew inspect).
    Look(LookScreen),
    /// The window of what lies on the tile and in its containers.
    Things,
    /// Open the window of what lies under the tile's floor.
    UnderFloor,
    /// Open the window of the rule the tile goes by its signal wire with.
    WireRule,
    /// Open the Health page of the person with this id.
    MedicalOrders(u64),
    /// Choose other parts for the machine there, turning to it first.
    Parts { face: Option<(i8, i8)> },
    /// Turn (if `face`) and open the build menu for the tile.
    Build { face: Option<(i8, i8)> },
    /// Open the container with this `PersistId` (a box on the floor, a
    /// storage unit) as a pane of the inventory.
    OpenContainer(u64),
    /// Treat the person `patient` with the carried `item`, at the target
    /// zone (the window knows it).
    Treat { patient: u64, item: u64 },
    /// Show the health analyzer's readout of the person with this id.
    Scan(u64),
}

/// The effect of acting on tile `(x, y)` with `command`: in reach it is
/// enqueued; near, the player turns first and acts in the same go; far, the player turns towards it and is told "Too far".
fn act(p: PlayerAt, x: u16, y: u16, span: Span, command: PlayerCommand) -> ClickEffect {
    match reach(p, x, y, span) {
        Reach::InReach => ClickEffect::Enqueue {
            commands: vec![command],
            message: None,
        },
        Reach::Turn(dx, dy) => ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Face { dx, dy }, command],
            message: None,
        },
        Reach::TooFar(dir) => ClickEffect::Enqueue {
            commands: dir
                .map(|(dx, dy)| PlayerCommand::Face { dx, dy })
                .into_iter()
                .collect(),
            message: Some(TOO_FAR),
        },
    }
}

/// Put the carried `item` down at point `(x, y)`, in tiles, on the player's
/// tile or one in front of them.
pub fn put_down(item: u64, (x, y): (f32, f32), p: PlayerAt) -> ClickEffect {
    let (tx, ty) = (x.max(0.0) as u16, y.max(0.0) as u16);
    let way = |to: u16, from: u16| (i32::from(to) - i32::from(from)).clamp(-1, 1) as i8;
    let command = PlayerCommand::Place {
        item,
        count: u16::MAX,
        dx: way(tx, p.x),
        dy: way(ty, p.y),
        spot: crate::game::spots::Spot::at(x - f32::from(tx), y - f32::from(ty)),
    };
    act(p, tx, ty, Span::Cone, command)
}

/// Open container `id` on tile `(x, y)`: on or next to the player's tile,
/// whichever way they face ([`crate::game::equipment::outside`]); farther,
/// they turn towards it and are told "Too far".
pub fn open_container(p: PlayerAt, x: u16, y: u16, id: u64) -> ClickEffect {
    match reach(p, x, y, Span::Cone) {
        Reach::InReach | Reach::Turn(..) => ClickEffect::OpenContainer(id),
        Reach::TooFar(dir) => ClickEffect::Enqueue {
            commands: dir
                .map(|(dx, dy)| PlayerCommand::Face { dx, dy })
                .into_iter()
                .collect(),
            message: Some(TOO_FAR),
        },
    }
}

/// `effect` of using what `look` shows, or nothing but word of it when the
/// player is next to it but not on the side it is used from
/// ([`crate::game::front`]). Farther off they are told so first.
pub(crate) fn from_its_side(look: &TileLook, p: PlayerAt, effect: ClickEffect) -> ClickEffect {
    let near = p.x.abs_diff(look.x) <= 1 && p.y.abs_diff(look.y) <= 1;
    if !near || look.access.reaches((look.x, look.y), (p.x, p.y)) {
        return effect;
    }
    ClickEffect::Enqueue {
        commands: Vec::new(),
        message: Some(look.access.wrong_side()),
    }
}

/// The `UseTile` command for tile `(x, y)` from the player at `p`.
fn use_tile(p: PlayerAt, x: u16, y: u16) -> PlayerCommand {
    let dx = (i32::from(x) - i32::from(p.x)).clamp(-1, 1) as i8;
    let dy = (i32::from(y) - i32::from(p.y)).clamp(-1, 1) as i8;
    PlayerCommand::UseTile { dx, dy }
}

/// The item a click picks up: the newest stack whose default use is
/// `PickUp` (as **G** takes the newest), whole.
fn pick_up_target(look: &TileLook) -> Option<PlayerCommand> {
    look.items
        .iter()
        .rev()
        .find(|i| i.default_use == Use::PickUp)
        .map(|i| PlayerCommand::PickUp {
            item: i.id,
            count: u16::MAX,
        })
}

/// Whether a click uses the tile: its default use toggles or pilots, or
/// it has none and a wall light hangs over it (the click switches that).
fn usable(look: &TileLook) -> bool {
    match look.tile_use {
        Use::Toggle | Use::Pilot | Use::Press => true,
        Use::Nothing => look.fixtures.iter().any(|f| f.switched),
        Use::Browse | Use::PickUp | Use::Scan => false,
    }
}

/// Said when the body scanner has nobody to read.
pub const NOBODY_TO_SCAN: &str = "Nobody lies on the scanner";
/// Said when the body scanner has no power.
pub const NO_POWER: &str = "It has no power";

/// Reading the body scanner `look` shows: whoever lies on it, when it is
/// powered and the player is on a side it is used from. Farther, the
/// player turns towards it and is told it is too far.
pub fn read_scanner(look: &TileLook, player: PlayerAt) -> ClickEffect {
    let say = |message| ClickEffect::Enqueue {
        commands: Vec::new(),
        message: Some(message),
    };
    match look.lying {
        _ if look.power_draw > 0 && !look.powered => say(NO_POWER),
        Some(id) => {
            let scan = menu::beside(player, look.x, look.y, ClickEffect::Scan(id));
            from_its_side(look, player, scan)
        }
        None => say(NOBODY_TO_SCAN),
    }
}

/// A left click on the tile `look` describes.
///
/// - A body scanner: read whoever lies on it ([`read_scanner`]).
/// - Crew there: inspect the first (passive: never disturbs them).
/// - An item to pick up: pick up its whole stack.
/// - A storage tile: open its unit ([`open_container`]).
/// - A tile that toggles or is piloted: use it; a tile with no use of its
///   own under a wall light: switch the light.
/// - Anything else: the detailed look window.
///
/// Using or picking up needs reach: a near tile the player doesn't face
/// turns them and acts at once; a far one turns them towards it
/// and says "Too far". Some things are used from some sides only. Looking works at any range.
pub fn left_click(look: &TileLook, player: PlayerAt) -> ClickEffect {
    if look.tile_use == Use::Scan && !look.dark() {
        return read_scanner(look, player);
    }
    if let Some(crew) = look.crew.first() {
        return ClickEffect::Look(LookScreen::inspect(look, crew.id));
    }
    if let Some(command) = pick_up_target(look) {
        return act(player, look.x, look.y, Span::Cone, command);
    }
    if let (Use::Browse, Some(id)) = (look.tile_use, look.storage) {
        let open = open_container(player, look.x, look.y, id);
        return from_its_side(look, player, open);
    }
    if usable(look) {
        let command = use_tile(player, look.x, look.y);
        let used = act(player, look.x, look.y, Span::Cone, command);
        return from_its_side(look, player, used);
    }
    ClickEffect::Look(LookScreen::detailed(look))
}

/// The tile's use as a menu row: "Open", "Seal", "Switch off", "Take the
/// helm", or for a tile with no use of its own under a wall light,
/// "Switch off wall light" (the light the click switches).
pub fn use_label(look: &TileLook) -> Option<String> {
    let label = match look.tile_use {
        Use::Toggle => match look.state {
            Some(TileState::Door { open: true }) => "Close",
            Some(TileState::Door { open: false }) => "Open",
            Some(TileState::Airlock { sealed: true }) => "Unseal",
            Some(TileState::Airlock { sealed: false }) => "Seal",
            Some(TileState::Machine { on: false })
                if look.tile == crate::game::world::TileKind::PipeValve =>
            {
                "Open"
            }
            _ if look.tile == crate::game::world::TileKind::PipeValve => "Shut",
            Some(TileState::Machine { on: false }) => "Switch on",
            Some(TileState::Machine { on: true } | TileState::Working { .. }) | None => {
                "Switch off"
            }
        },
        Use::Pilot => "Take the helm",
        Use::Press => "Press",
        Use::Nothing => {
            let f = look.fixtures.iter().find(|f| f.switched)?;
            let switch = if f.on { "Switch off" } else { "Switch on" };
            return Some(format!("{switch} {}", f.name.to_lowercase()));
        }
        Use::Browse | Use::PickUp => return None,
        Use::Scan => "Read the scanner",
    };
    Some(label.to_string())
}

/// A window pixel `(wx, wy)` as a framebuffer pixel, for a `win`-sized
/// window drawn from an `fb`-sized framebuffer (stretched to fill it).
pub fn window_to_framebuffer(wx: f64, wy: f64, win: (u32, u32), fb: (u32, u32)) -> (f32, f32) {
    let sx = f64::from(fb.0) / f64::from(win.0.max(1));
    let sy = f64::from(fb.1) / f64::from(win.1.max(1));
    ((wx * sx) as f32, (wy * sy) as f32)
}

pub mod aim;
mod body_rows;
pub mod crosshair;
mod look;
mod menu;
mod order_menu;

pub use look::*;
pub use menu::*;
pub use order_menu::*;

#[cfg(test)]
mod people_tests;
#[cfg(test)]
mod tests;
