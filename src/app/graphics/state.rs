//! What the window shows besides the world: open screens, view toggles,
//! the hovered tile and the transient message. Presentation only, never
//! part of the simulation.

use std::time::{Duration, Instant};

use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::ui::ViewSettings;

use super::inventory_panel::InventoryPanel;
use super::possession::Possession;
use super::screens::Screens;
use super::selection::SelectedPawns;
use super::time_control::{SimSpeed, TimeControl};

/// How long a transient message stays on screen.
const MESSAGE_TIME: Duration = Duration::from_secs(2);

/// The view, debug and overlay toggles (F2 to F6).
pub(super) struct ViewToggles {
    /// F3: the debug text overlay.
    pub debug_overlay: bool,
    /// F4: crew path dots.
    pub path_debug: bool,
    /// F5: the atmosphere overlay.
    pub atmos: AtmosOverlayMode,
    /// F6: lighting on or off.
    pub lighting: bool,
    /// F2: the subfloor view, showing what is laid under every floor plate.
    pub subfloor: bool,
}

impl Default for ViewToggles {
    fn default() -> Self {
        ViewToggles {
            debug_overlay: false,
            path_debug: false,
            atmos: AtmosOverlayMode::Off,
            lighting: true,
            subfloor: false,
        }
    }
}

/// Everything the graphics loop keeps between frames.
#[derive(Default)]
pub(super) struct UiState {
    /// The open screens, topmost last.
    pub screens: Screens,
    /// The inventory panel and its tab (not a screen: the game goes on
    /// around it).
    pub inventory: InventoryPanel,
    pub view: ViewToggles,
    /// What was made last, and of what.
    pub last_made: super::screens::LastMade,
    /// What things were built of last.
    pub last_built: super::screens::LastBuilt,
    /// The world as last read from the engine. Between ticks, whoever
    /// changes the world has it forgotten (`GraphicsApp::update`).
    pub world: starstrata::render::snapshot::SnapshotCache,
    /// What the possessed person saw, kept while nothing changes.
    pub sight_cache: starstrata::render::sight::SightCache,
    /// The speed the player picked (Space, 1 to 3).
    pub time: TimeControl,
    /// Who was possessed last, and clicks on people.
    pub possession: Possession,
    /// Who is selected in the free camera.
    pub selection: SelectedPawns,
    /// The things picked, and those the next click sends somewhere.
    pub picks: super::picks::Picks,
    /// The free camera's build tool, if one is in hand.
    pub build: super::build_mode::BuildMode,
    /// The alert cards: which are dismissed.
    pub alerts: super::alerts_panel::AlertsPanel,
    /// Where something looked for is shown to be.
    pub pointer: super::pointer::Pointer,
    /// Whom the free camera follows.
    pub following: Option<super::follow::Following>,
    /// The skills panel (K).
    pub skills: super::skills_panel::SkillsPanel,
    /// Finds the words that matter in what is there to be read; made with
    /// the first frame.
    pub words: std::cell::OnceCell<starstrata::render::ui::Lexicon>,
    /// The activity log's panel (L).
    pub activity: super::activity_panel::ActivityPanel,
    /// Whether the debug menu (F1) is open.
    pub debug_menu: bool,
    /// The resource readout and its menu (R in the free camera).
    pub resources: super::resource_panel::ResourcePanel,
    /// The display of the helm the possessed person is at.
    pub helm: super::helm_panel::HelmPanel,
    /// The suit panel of the possessed person.
    pub suit: super::suit_panel::SuitPanel,
    /// The helm controls last sent to the engine, while piloting.
    pub helm_sent: Option<(i8, i8, i8)>,
    /// The left button went down on the world with a cutter in hand: it cuts
    /// until it is let go of.
    pub cutting: bool,
    /// The WASD walk of the possessed person.
    pub walk: super::walk::Walk,
    /// The hovered tile's look, kept until the cursor moves to another tile
    /// or the game ticks: `(tile, tick, look)`.
    pub hover: Option<((u16, u16), u64, starstrata::game::TileLook)>,
    /// What the possessed person saw in the last frame; `None` when
    /// everything is shown.
    pub sight: Option<starstrata::render::sight::SightField>,
    /// A transient message and when it was set.
    pub message: Option<(String, Instant)>,
    /// The options file, where settings changed in game are written.
    pub options_path: std::path::PathBuf,
    /// The start zoom and menu size settings.
    pub settings: ViewSettings,
    /// How much Windows enlarges things on the window's monitor.
    pub windows_scale: f32,
    /// Zooming that has not come to rest.
    pub zooming: Option<super::zoom::Zooming>,
    /// The name last saved or loaded: the save page starts with it.
    pub save_name: String,
    /// Shots, what they throw off and the marks they leave.
    pub shots: starstrata::render::shots::ShotEffects,
    /// Fires on screen.
    pub flames: starstrata::render::flames::Flames,
    /// Mining modules at work on screen.
    pub drilling: starstrata::render::drilling::Drilling,
    /// Engines at work on screen.
    pub exhaust: starstrata::render::exhaust::Exhaust,
    /// The turning heads of laser turrets.
    pub turret_heads: starstrata::render::turret_heads::TurretHeads,
    /// The crosshair stands in for the cursor.
    pub aiming: bool,
    /// Grids swinging to a new up after a dock or an undock.
    pub reorient: starstrata::render::reorient::Reorient,
    /// The view swinging to the up of a hull just caught.
    pub landing: starstrata::render::landing::Landing,
    /// The body part treatment is aimed at, picked on the health doll.
    pub target: starstrata::game::medical::BodyPart,
}

impl UiState {
    /// Whether floors are seen through to what lies under them: with the
    /// subfloor view on, or a tool in hand that works there.
    pub fn sees_under_floors(&self) -> bool {
        self.view.subfloor || self.build.is_under_floor()
    }

    /// The speed ticks run at now: none while a screen that pauses the game
    /// is open, else the player's pick.
    pub fn speed(&self) -> SimSpeed {
        if self.screens.pauses_game() {
            SimSpeed::Paused
        } else {
            self.time.speed()
        }
    }

    /// Whether the view-grid tile `(x, y)` shows: the mouse finds nothing
    /// where it does not.
    pub fn sees(&self, (x, y): (u16, u16)) -> bool {
        let field = self.sight.as_ref();
        field.is_none_or(|f| f.sees(i32::from(x), i32::from(y)))
    }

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
