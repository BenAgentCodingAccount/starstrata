use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use std::io::{self, Write};
use std::time::Duration;

use crate::game::MoveIntent;

/// Input actions recognized by the game.
///
/// This enum is engine-agnostic and contains only raw input mappings.
/// Game logic should translate these into intent commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarstrataInput {
    /// Move up (W)
    Up,
    /// Move down (S)
    Down,
    /// Move left (A)
    Left,
    /// Move right (D)
    Right,
    /// Turn to face up without moving (Up arrow)
    FaceUp,
    /// Turn to face down without moving (Down arrow)
    FaceDown,
    /// Turn to face left without moving (Left arrow)
    FaceLeft,
    /// Turn to face right without moving (Right arrow)
    FaceRight,
    /// Back out (Escape): close the open screen, cancel a prompt, or, with
    /// nothing open, open the escape menu (the terminal quits).
    Back,
    /// Skip turn / wait (Space or Period)
    Skip,
    /// Zoom in (increase camera zoom factor)
    ZoomIn,
    /// Zoom out (decrease camera zoom factor)
    ZoomOut,
    /// Pan camera up (world shifts down on screen)
    PanUp,
    /// Pan camera down (world shifts up on screen)
    PanDown,
    /// Pan camera left (world shifts right on screen)
    PanLeft,
    /// Pan camera right (world shifts left on screen)
    PanRight,
    /// Open or close the debug menu (F1, graphics mode only)
    ToggleDebugMenu,
    /// Open or close the activity log (L).
    ToggleActivityLog,
    /// Toggle debug overlay (F3, graphics mode only)
    ToggleDebugOverlay,
    /// Confirm / activate (Enter)
    Confirm,
    /// Interact with the tile the player faces (E)
    Interact,
    /// Open the build menu for the faced tile (B)
    Build,
    /// Pick up item on player's tile (G)
    PickUp,
    /// Drop item from inventory slot 0-9 (1-9, 0)
    Drop(u8),
    /// Toggle inventory screen (I)
    ToggleInventory,
    /// Open or close the skills panel (K).
    ToggleSkills,
    /// Open or close the list of production machines (comma).
    ToggleProduction,
    /// Make the other hand the active one (X, as in tg), in the game and in
    /// the inventory.
    SwapHands,
    /// Use the gun in the active hand: into both hands, or back to one
    /// (Z, use in hand in tg)
    Wield,
    /// Reload the gun or magazine in the active hand (F)
    Reload,
    /// The inventory's item menu for the item under its cursor (M), as a
    /// right click opens it.
    ItemMenu,
    /// Toggle path debug view (F4, graphics mode only)
    TogglePathDebug,
    /// Cycle the atmosphere overlay off → pressure → temperature → off (F5, graphics mode only)
    CycleAtmosOverlay,
    /// Toggle lighting off → on → off (F6, graphics mode only)
    ToggleLighting,
    /// Toggle the subfloor view: show the cables (and anything else laid
    /// on the subfloor) under every floor plate (F2, graphics mode only)
    ToggleSubfloorView,
    /// Debug: move the player onto the next grid (F7, graphics mode only)
    DebugBoardNextGrid,
    /// Switch internals: breathe from the worn tank, or the air (T)
    ToggleInternals,
    /// Shut or open the suit helmet's visor (P)
    ToggleVisor,
    /// Switch the suit's thrusters while adrift (Y)
    ToggleSuitRcs,
    /// Debug: hurt the player, 10 brute on a random part (F8)
    DebugHurt,
    /// Debug: heal the player whole (F9)
    DebugHeal,
    /// Debug: a raider ship comes for the station (F12)
    DebugRaidShip,
    /// Debug: bring in three armed raiders near the player's people (F10)
    DebugSpawnRaiders,
    /// Fill the whole screen, or go back to a window (F11, graphics mode
    /// only)
    ToggleFullScreen,
    /// Debug: set a box alight ahead of the player (Insert; F11 in a
    /// terminal)
    DebugStartFire,
    /// With nobody possessed, look at the grid before (`[`) or after
    /// (`]`) the one in view
    LookAtGrid { forward: bool },
    /// One of the free camera's shortcut keys (graphics mode only).
    Free(FreeKey),
    /// Climb up the ladder the player stands on (Page Up)
    ClimbUp,
    /// Climb down the ladder the player stands on (Page Down)
    ClimbDown,
    /// Lie down, or get up (R)
    Rest,
    /// Pause the game, or go on (Space, graphics mode only)
    TogglePause,
    /// Let go of the possessed person, or go back to them (Tab, graphics
    /// mode only)
    TogglePossession,
    /// Select inventory row by slot number (number keys 1-9, 0 while menu is
    /// open); with nothing open in graphics mode, 1 to 3 set the speed
    SlotKey(u8),
    /// Left mouse button pressed at window pixel `(x, y)` (graphics mode
    /// only): use, pick up, or look at the tile, or click a menu row.
    MouseLeft { x: i32, y: i32 },
    /// Right mouse button pressed at window pixel `(x, y)` (graphics mode
    /// only): the tile's dropdown menu.
    MouseRight { x: i32, y: i32 },
    /// A character typed into a text field (graphics mode only, while one
    /// is open: keys then type instead of acting).
    TextChar(char),
    /// Delete the text field's last character (Backspace).
    TextBackspace,
}

/// The `(dx, dy)` facing direction for a `Face*` input, or `None` for any
/// other input.
pub fn face_direction(input: StarstrataInput) -> Option<(i8, i8)> {
    match input {
        StarstrataInput::FaceUp => Some((0, -1)),
        StarstrataInput::FaceDown => Some((0, 1)),
        StarstrataInput::FaceLeft => Some((-1, 0)),
        StarstrataInput::FaceRight => Some((1, 0)),
        _ => None,
    }
}

/// The free camera's shortcut keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeKey {
    /// The mass deconstruct tool in hand, or away (V)
    Deconstruct,
    /// The tool that cancels plans in hand, or away (C)
    Cancel,
    /// Plan another of what is under the mouse (Q)
    Another,
    /// Select all of the crew (O)
    Everyone,
    /// Look at who is selected (H)
    ToSelected,
    /// Look at the next alert (N)
    NextAlert,
    /// Raise the alarm, or call it off (U)
    Alarm,
    /// Trade with the trader docked (J)
    Trade,
}

/// Maps a crossterm KeyEvent to a StarstrataInput.
///
/// WASD moves (and turns to face the move); the arrow keys turn in place.
/// With Shift, either set pans the camera.
///
/// This is a pure function for testability. Modifiers matter only for
/// Shift (pan) and Ctrl+C, which backs out like Esc: raw mode delivers it
/// as a key rather than a signal. Q is not bound (an unbound key waits).
pub fn map_key(key: KeyEvent) -> Option<StarstrataInput> {
    // Only process key press events, not release or repeat
    if key.kind != event::KeyEventKind::Press {
        return None;
    }

    match key.code {
        KeyCode::Char('c') | KeyCode::Char('C')
            if key.modifiers.contains(KeyModifiers::CONTROL) =>
        {
            Some(StarstrataInput::Back)
        }
        KeyCode::Char('w') | KeyCode::Char('W') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanUp)
            } else {
                Some(StarstrataInput::Up)
            }
        }
        KeyCode::Up => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanUp)
            } else {
                Some(StarstrataInput::FaceUp)
            }
        }
        KeyCode::Char('s') | KeyCode::Char('S') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanDown)
            } else {
                Some(StarstrataInput::Down)
            }
        }
        KeyCode::Down => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanDown)
            } else {
                Some(StarstrataInput::FaceDown)
            }
        }
        KeyCode::Char('a') | KeyCode::Char('A') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanLeft)
            } else {
                Some(StarstrataInput::Left)
            }
        }
        KeyCode::Left => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanLeft)
            } else {
                Some(StarstrataInput::FaceLeft)
            }
        }
        KeyCode::Char('d') | KeyCode::Char('D') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanRight)
            } else {
                Some(StarstrataInput::Right)
            }
        }
        KeyCode::Right => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Some(StarstrataInput::PanRight)
            } else {
                Some(StarstrataInput::FaceRight)
            }
        }
        KeyCode::Esc => Some(StarstrataInput::Back),
        KeyCode::Char(' ') | KeyCode::Char('.') => Some(StarstrataInput::Skip),
        KeyCode::Char('+') | KeyCode::Char('=') => Some(StarstrataInput::ZoomIn),
        KeyCode::Char('-') => Some(StarstrataInput::ZoomOut),
        KeyCode::Enter => Some(StarstrataInput::Confirm),
        KeyCode::PageUp => Some(StarstrataInput::ClimbUp),
        KeyCode::PageDown => Some(StarstrataInput::ClimbDown),
        KeyCode::Char('r') | KeyCode::Char('R') => Some(StarstrataInput::Rest),
        KeyCode::Char('g') | KeyCode::Char('G') => Some(StarstrataInput::PickUp),
        KeyCode::Char('e') | KeyCode::Char('E') => Some(StarstrataInput::Interact),
        KeyCode::Char('b') | KeyCode::Char('B') => Some(StarstrataInput::Build),
        KeyCode::Char('i') | KeyCode::Char('I') => Some(StarstrataInput::ToggleInventory),
        KeyCode::Char('x') | KeyCode::Char('X') => Some(StarstrataInput::SwapHands),
        KeyCode::Char('z') | KeyCode::Char('Z') => Some(StarstrataInput::Wield),
        KeyCode::Char('f') | KeyCode::Char('F') => Some(StarstrataInput::Reload),
        KeyCode::Char('m') | KeyCode::Char('M') => Some(StarstrataInput::ItemMenu),
        KeyCode::Char('1') => Some(StarstrataInput::Drop(0)),
        KeyCode::Char('2') => Some(StarstrataInput::Drop(1)),
        KeyCode::Char('3') => Some(StarstrataInput::Drop(2)),
        KeyCode::Char('4') => Some(StarstrataInput::Drop(3)),
        KeyCode::Char('5') => Some(StarstrataInput::Drop(4)),
        KeyCode::Char('6') => Some(StarstrataInput::Drop(5)),
        KeyCode::Char('7') => Some(StarstrataInput::Drop(6)),
        KeyCode::Char('8') => Some(StarstrataInput::Drop(7)),
        KeyCode::Char('9') => Some(StarstrataInput::Drop(8)),
        KeyCode::Char('0') => Some(StarstrataInput::Drop(9)),
        KeyCode::Char('t') | KeyCode::Char('T') => Some(StarstrataInput::ToggleInternals),
        KeyCode::Char('p') | KeyCode::Char('P') => Some(StarstrataInput::ToggleVisor),
        KeyCode::Char('y') | KeyCode::Char('Y') => Some(StarstrataInput::ToggleSuitRcs),
        KeyCode::F(8) => Some(StarstrataInput::DebugHurt),
        KeyCode::F(9) => Some(StarstrataInput::DebugHeal),
        KeyCode::F(10) => Some(StarstrataInput::DebugSpawnRaiders),
        KeyCode::F(12) => Some(StarstrataInput::DebugRaidShip),
        KeyCode::F(11) => Some(StarstrataInput::DebugStartFire),
        KeyCode::Char('[') => Some(StarstrataInput::LookAtGrid { forward: false }),
        KeyCode::Char(']') => Some(StarstrataInput::LookAtGrid { forward: true }),
        _ => Some(StarstrataInput::Skip), // Unknown keys map to Skip
    }
}

/// The medical command an input queues: internals, and the debug hurt and
/// heal. The same in the window and the terminal.
pub fn medical_command(input: StarstrataInput) -> Option<crate::game::world::PlayerCommand> {
    use crate::game::medical::DamageKind;
    use crate::game::world::PlayerCommand;
    match input {
        StarstrataInput::ToggleInternals => Some(PlayerCommand::ToggleInternals),
        StarstrataInput::DebugHurt => Some(PlayerCommand::DebugHurt {
            kind: DamageKind::Brute,
            part: None,
            amount: 1000,
        }),
        StarstrataInput::DebugHeal => Some(PlayerCommand::DebugHeal),
        _ => None,
    }
}

/// Polls for input with a timeout.
///
/// Returns `Ok(Some(input))` if a recognized key was pressed,
/// `Ok(None)` if the timeout elapsed with no input,
/// or `Err` if an I/O error occurred.
///
/// This function assumes raw mode is already enabled.
pub fn poll_input(timeout_ms: u64) -> io::Result<Option<StarstrataInput>> {
    if event::poll(Duration::from_millis(timeout_ms))? {
        if let Event::Key(key) = event::read()? {
            return Ok(map_key(key));
        }
    }
    Ok(None)
}

/// Determines whether a held movement key should enqueue a `MoveIntent`.
///
/// This is a pure function for testability. It returns `Some(MoveIntent)`
/// only when the input queue is empty (`queued_intents == 0`) and the
/// held input is a movement direction (`Up`, `Down`, `Left`, `Right`).
/// Returns `None` for:
/// - Non-empty queue (prevents backlog buildup while holding a key)
/// - No input held (`held == None`)
/// - Pan inputs (`PanUp`, `PanDown`, `PanLeft`, `PanRight`) - camera pan
///   is handled separately and not rate-limited by the queue
/// - Non-movement inputs (`Back`, `Skip`, `ZoomIn`, `ZoomOut`, `ToggleDebugOverlay`)
///
/// This ensures:
/// - While a movement key is held, at most one intent is queued per tick
/// - Whether a key counts as tapped or held, and when the next step may be
///   sent, is the window's to say (`src/app/graphics/walk.rs`)
pub fn held_move_to_enqueue(
    queued_intents: usize,
    held: Option<StarstrataInput>,
) -> Option<MoveIntent> {
    // Only enqueue when queue is empty to prevent backlog
    if queued_intents > 0 {
        return None;
    }

    // Convert held movement input to MoveIntent
    match held {
        Some(StarstrataInput::Up) => Some(MoveIntent::up()),
        Some(StarstrataInput::Down) => Some(MoveIntent::down()),
        Some(StarstrataInput::Left) => Some(MoveIntent::left()),
        Some(StarstrataInput::Right) => Some(MoveIntent::right()),
        // Pan inputs, None, or other inputs -> don't enqueue
        _ => None,
    }
}

/// RAII guard that ensures raw mode is disabled on drop.
///
/// Created by `enable_raw()`. The guard is idempotent: dropping multiple
/// guards is safe (though only the last one will actually disable raw mode).
pub struct RawGuard {
    enabled: bool,
}

impl RawGuard {
    /// Creates a new guard, enabling raw mode.
    pub fn new() -> io::Result<Self> {
        crossterm::terminal::enable_raw_mode()?;
        Ok(Self { enabled: true })
    }
}

impl Drop for RawGuard {
    fn drop(&mut self) {
        if self.enabled {
            if let Err(e) = crossterm::terminal::disable_raw_mode() {
                // Non-panicking: panicking in Drop during unwinding aborts.
                let _ = writeln!(
                    io::stderr(),
                    "starstrata: failed to disable raw mode on cleanup: {e}"
                );
            }
        }
    }
}

/// Enables raw mode and returns a guard that will disable it on drop.
///
/// This is idempotent: calling multiple times returns multiple guards,
/// but raw mode is only enabled once. The last guard dropped will disable it.
///
/// Prefer this over `disable_raw()` for exception safety.
pub fn enable_raw() -> io::Result<RawGuard> {
    RawGuard::new()
}

/// Disables raw mode directly.
///
/// This is idempotent: safe to call multiple times.
/// Prefer `enable_raw()` with a guard for exception safety.
pub fn disable_raw() -> io::Result<()> {
    crossterm::terminal::disable_raw_mode()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};

    fn make_key_event(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        }
    }

    #[test]
    fn test_map_key_up() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Up)),
            Some(StarstrataInput::FaceUp),
            "the Up arrow turns in place"
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('w'))),
            Some(StarstrataInput::Up)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('W'))),
            Some(StarstrataInput::Up)
        );
    }

    #[test]
    fn test_map_key_down() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Down)),
            Some(StarstrataInput::FaceDown),
            "the Down arrow turns in place"
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('s'))),
            Some(StarstrataInput::Down)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('S'))),
            Some(StarstrataInput::Down)
        );
    }

    #[test]
    fn test_map_key_left() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Left)),
            Some(StarstrataInput::FaceLeft),
            "the Left arrow turns in place"
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('a'))),
            Some(StarstrataInput::Left)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('A'))),
            Some(StarstrataInput::Left)
        );
    }

    #[test]
    fn test_map_key_right() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Right)),
            Some(StarstrataInput::FaceRight),
            "the Right arrow turns in place"
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('d'))),
            Some(StarstrataInput::Right)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('D'))),
            Some(StarstrataInput::Right)
        );
    }

    #[test]
    fn test_map_key_shift_arrows_pan() {
        for (code, pan) in [
            (KeyCode::Up, StarstrataInput::PanUp),
            (KeyCode::Down, StarstrataInput::PanDown),
            (KeyCode::Left, StarstrataInput::PanLeft),
            (KeyCode::Right, StarstrataInput::PanRight),
        ] {
            let mut key = make_key_event(code);
            key.modifiers = KeyModifiers::SHIFT;
            assert_eq!(map_key(key), Some(pan));
        }
    }

    #[test]
    fn face_direction_maps_each_face_input() {
        assert_eq!(face_direction(StarstrataInput::FaceUp), Some((0, -1)));
        assert_eq!(face_direction(StarstrataInput::FaceDown), Some((0, 1)));
        assert_eq!(face_direction(StarstrataInput::FaceLeft), Some((-1, 0)));
        assert_eq!(face_direction(StarstrataInput::FaceRight), Some((1, 0)));
        assert_eq!(face_direction(StarstrataInput::Up), None);
    }

    #[test]
    fn test_map_key_back() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('q'))),
            Some(StarstrataInput::Skip),
            "Q no longer quits: like any unbound key, it waits"
        );
        let mut ctrl_c = make_key_event(KeyCode::Char('c'));
        ctrl_c.modifiers = KeyModifiers::CONTROL;
        assert_eq!(map_key(ctrl_c), Some(StarstrataInput::Back));
        assert_eq!(
            map_key(make_key_event(KeyCode::Esc)),
            Some(StarstrataInput::Back)
        );
    }

    #[test]
    fn test_map_key_skip() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Char(' '))),
            Some(StarstrataInput::Skip)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('.'))),
            Some(StarstrataInput::Skip)
        );
    }

    #[test]
    fn test_map_key_zoom_in() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('+'))),
            Some(StarstrataInput::ZoomIn)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('='))),
            Some(StarstrataInput::ZoomIn)
        );
    }

    #[test]
    fn test_map_key_zoom_out() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('-'))),
            Some(StarstrataInput::ZoomOut)
        );
    }

    #[test]
    fn test_map_key_unknown_maps_to_skip() {
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('q'))),
            Some(StarstrataInput::Skip)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('p'))),
            Some(StarstrataInput::ToggleVisor)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Enter)),
            Some(StarstrataInput::Confirm)
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Tab)),
            Some(StarstrataInput::Skip)
        );
    }

    #[test]
    fn test_map_key_number_drops_whole_stack() {
        // Terminal mode: number keys map to Drop(slot); the terminal loop turns
        // these into PlayerCommand::Drop { slot, count: u16::MAX } (whole stack).
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('1'))),
            Some(StarstrataInput::Drop(0))
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('5'))),
            Some(StarstrataInput::Drop(4))
        );
        assert_eq!(
            map_key(make_key_event(KeyCode::Char('0'))),
            Some(StarstrataInput::Drop(9))
        );
    }

    #[test]
    fn test_map_key_ignores_release() {
        let mut key = make_key_event(KeyCode::Up);
        key.kind = KeyEventKind::Release;
        assert_eq!(map_key(key), None);
    }

    #[test]
    fn test_map_key_ignores_repeat() {
        let mut key = make_key_event(KeyCode::Up);
        key.kind = KeyEventKind::Repeat;
        assert_eq!(map_key(key), None);
    }

    #[test]
    fn test_starstrata_input_debug() {
        let input = StarstrataInput::Up;
        let debug_str = format!("{:?}", input);
        assert_eq!(debug_str, "Up");
    }

    #[test]
    fn test_starstrata_input_equality() {
        assert_eq!(StarstrataInput::Up, StarstrataInput::Up);
        assert_ne!(StarstrataInput::Up, StarstrataInput::Down);
    }

    #[test]
    fn test_held_move_to_enqueue_queue_empty_right_held() {
        // Queue empty and Right held -> Some(MoveIntent::right())
        let result = held_move_to_enqueue(0, Some(StarstrataInput::Right));
        assert_eq!(result, Some(MoveIntent::right()));
    }

    #[test]
    fn test_held_move_to_enqueue_queue_not_empty() {
        // Queue not empty -> None
        let result = held_move_to_enqueue(1, Some(StarstrataInput::Right));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(5, Some(StarstrataInput::Up));
        assert_eq!(result, None);
    }

    #[test]
    fn test_held_move_to_enqueue_nothing_held() {
        // Nothing held -> None
        let result = held_move_to_enqueue(0, None);
        assert_eq!(result, None);
    }

    #[test]
    fn test_held_move_to_enqueue_pan_input() {
        // Pan input -> None (camera pan handled separately)
        let result = held_move_to_enqueue(0, Some(StarstrataInput::PanRight));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::PanUp));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::PanLeft));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::PanDown));
        assert_eq!(result, None);
    }

    #[test]
    fn test_held_move_to_enqueue_other_inputs() {
        // Other inputs (Back, Skip, ZoomIn, ZoomOut, ToggleDebugOverlay) -> None
        let result = held_move_to_enqueue(0, Some(StarstrataInput::Back));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::Skip));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::ZoomIn));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::ZoomOut));
        assert_eq!(result, None);

        let result = held_move_to_enqueue(0, Some(StarstrataInput::ToggleDebugOverlay));
        assert_eq!(result, None);
    }

    #[test]
    fn test_held_move_to_enqueue_all_directions() {
        // Test all four movement directions
        assert_eq!(
            held_move_to_enqueue(0, Some(StarstrataInput::Up)),
            Some(MoveIntent::up())
        );
        assert_eq!(
            held_move_to_enqueue(0, Some(StarstrataInput::Down)),
            Some(MoveIntent::down())
        );
        assert_eq!(
            held_move_to_enqueue(0, Some(StarstrataInput::Left)),
            Some(MoveIntent::left())
        );
        assert_eq!(
            held_move_to_enqueue(0, Some(StarstrataInput::Right)),
            Some(MoveIntent::right())
        );
    }
}
