//! What the window shows besides the world: open screens, view toggles,
//! the hovered tile and the transient message. Presentation only, never
//! part of the simulation.

use std::time::{Duration, Instant};

use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::mouse::{ContextMenu, LookScreen};
use starstrata::render::ui::{BuildScreen, EscapeMenu, HelmScreen, InventoryScreen, PickUpScreen};

/// How long a transient message stays on screen.
const MESSAGE_TIME: Duration = Duration::from_secs(2);

/// The screens that can be open. Several may be set at once; input goes to
/// the right-click menu first, then the look window, then the rest.
#[derive(Default)]
pub(super) struct Screens {
    pub inventory: Option<InventoryScreen>,
    pub pickup: Option<PickUpScreen>,
    pub build: Option<BuildScreen>,
    pub helm: Option<HelmScreen>,
    /// The right-click menu.
    pub context: Option<ContextMenu>,
    /// The detailed look window.
    pub look: Option<LookScreen>,
    /// The escape menu (pauses the game); opens only with nothing else open.
    pub escape: Option<EscapeMenu>,
}

impl Screens {
    /// Whether any screen is open (keys then go to it, not the game).
    pub fn any_open(&self) -> bool {
        self.inventory.is_some()
            || self.pickup.is_some()
            || self.build.is_some()
            || self.helm.is_some()
            || self.context.is_some()
            || self.look.is_some()
            || self.escape.is_some()
    }

    /// Whether held WASD (walk or pan) is swallowed. The build screen is not
    /// in this list: its keys never reach the held set anyway.
    pub fn blocks_held_movement(&self) -> bool {
        self.inventory.is_some()
            || self.pickup.is_some()
            || self.helm.is_some()
            || self.context.is_some()
            || self.look.is_some()
            || self.escape.is_some()
    }

    /// Whether held `=`/`-` (zoom) is swallowed.
    pub fn blocks_held_zoom(&self) -> bool {
        self.inventory.is_some() || self.pickup.is_some() || self.escape.is_some()
    }
}

/// The debug and overlay toggles (F3 to F6).
pub(super) struct ViewToggles {
    /// F3: the debug text overlay.
    pub debug_overlay: bool,
    /// F4: crew path dots.
    pub path_debug: bool,
    /// F5: the atmosphere overlay.
    pub atmos: AtmosOverlayMode,
    /// F6: lighting on or off.
    pub lighting: bool,
}

impl Default for ViewToggles {
    fn default() -> Self {
        ViewToggles {
            debug_overlay: false,
            path_debug: false,
            atmos: AtmosOverlayMode::Off,
            lighting: true,
        }
    }
}

/// Everything the graphics loop keeps between frames.
#[derive(Default)]
pub(super) struct UiState {
    pub screens: Screens,
    pub view: ViewToggles,
    /// The helm controls last sent to the engine, while piloting.
    pub helm_sent: Option<(i8, i8, i8)>,
    /// The hovered tile's look, kept until the cursor moves to another tile
    /// or the game ticks: `(tile, tick, look)`.
    pub hover: Option<((u16, u16), u64, starstrata::game::TileLook)>,
    /// A transient message and when it was set.
    pub message: Option<(String, Instant)>,
    /// The options file, where settings changed in game are written.
    pub options_path: std::path::PathBuf,
    /// The start zoom setting: tiles each way from the player.
    pub start_tiles: u32,
    /// The name last saved or loaded: the save page starts with it.
    pub save_name: String,
    /// Grids swinging to a new up after a dock or an undock.
    pub reorient: starstrata::render::reorient::Reorient,
}

impl UiState {
    /// Show `text` as the transient message.
    pub fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now()));
    }

    /// The message to show now, dropping it once it has expired.
    pub fn current_message(&mut self) -> Option<&str> {
        if matches!(&self.message, Some((_, when)) if when.elapsed() >= MESSAGE_TIME) {
            self.message = None;
        }
        self.message.as_ref().map(|(text, _)| text.as_str())
    }
}
