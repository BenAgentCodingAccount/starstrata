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
use crate::render::ui::{Anchor, MenuAction, MenuState, UiElement};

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
    /// Turn (if `face`) and open the build menu for the tile.
    Build { face: Option<(i8, i8)> },
}

/// The effect of acting on tile `(x, y)` with `command`: in reach it is
/// enqueued; near, the player turns first (and, when `then_act`, acts in
/// the same go); far, the player turns towards it and is told "Too far".
fn act(
    p: PlayerAt,
    x: u16,
    y: u16,
    span: Span,
    command: PlayerCommand,
    then_act: bool,
) -> ClickEffect {
    match reach(p, x, y, span) {
        Reach::InReach => ClickEffect::Enqueue {
            commands: vec![command],
            message: None,
        },
        Reach::Turn(dx, dy) => {
            let mut commands = vec![PlayerCommand::Face { dx, dy }];
            if then_act {
                commands.push(command);
            }
            ClickEffect::Enqueue {
                commands,
                message: None,
            }
        }
        Reach::TooFar(dir) => ClickEffect::Enqueue {
            commands: dir
                .map(|(dx, dy)| PlayerCommand::Face { dx, dy })
                .into_iter()
                .collect(),
            message: Some(TOO_FAR),
        },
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

/// Whether the tile's own default use is something a click does.
fn usable(look: &TileLook) -> bool {
    matches!(look.tile_use, Use::Toggle | Use::Pilot)
}

/// A left click on the tile `look` describes.
///
/// - Crew there: inspect the first (passive: never disturbs them).
/// - An item to pick up: pick up its whole stack.
/// - A tile that toggles or is piloted: use it.
/// - Anything else: the detailed look window.
///
/// Using or picking up needs reach: a near tile the player doesn't face
/// only turns them (click again to act); a far one turns them towards it
/// and says "Too far". Looking works at any range.
pub fn left_click(look: &TileLook, player: PlayerAt) -> ClickEffect {
    if let Some(crew) = look.crew.first() {
        return ClickEffect::Look(LookScreen::inspect(look, crew.id));
    }
    if let Some(command) = pick_up_target(look) {
        return act(player, look.x, look.y, Span::Cone, command, false);
    }
    if usable(look) {
        let command = use_tile(player, look.x, look.y);
        return act(player, look.x, look.y, Span::Cone, command, false);
    }
    ClickEffect::Look(LookScreen::detailed(look))
}

/// The tile's use as a menu row: "Open", "Seal", "Switch off", "Take the
/// helm".
pub fn use_label(look: &TileLook) -> Option<&'static str> {
    match look.tile_use {
        Use::Toggle => Some(match look.state {
            Some(TileState::Door { open: true }) => "Close",
            Some(TileState::Door { open: false }) => "Open",
            Some(TileState::Airlock { sealed: true }) => "Unseal",
            Some(TileState::Airlock { sealed: false }) => "Seal",
            Some(TileState::Machine { on: false }) => "Switch on",
            Some(TileState::Machine { on: true }) | None => "Switch off",
        }),
        Use::Pilot => Some("Take the helm"),
        Use::Nothing | Use::Browse | Use::PickUp => None,
    }
}

/// One choice in the right-click menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuChoice {
    /// The tile's default use.
    Use,
    /// Pick up the stack with this id.
    PickUp(u64),
    /// Open the build menu for the tile.
    Build,
    /// Deconstruct the tile, or cancel its site (the command to enqueue).
    Site(PlayerCommand),
    /// Inspect the crew member with this id.
    Inspect(u64),
    /// Climb the ladder the player stands on, up (`true`) or down.
    Climb(bool),
    /// The detailed look window.
    Look,
}

/// The right-click menu: a dropdown at the cursor for one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenu {
    /// The tile it is for.
    pub look: TileLook,
    /// Where it was opened, in framebuffer pixels (its top-left corner).
    pub at: (i32, i32),
    /// The rows: label and choice.
    pub rows: Vec<(String, MenuChoice)>,
    /// Keyboard selection.
    pub menu: MenuState,
}

/// Result of an input to an open [`ContextMenu`] or [`LookScreen`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEffect {
    /// Nothing.
    None,
    /// Close it.
    Close,
    /// A row was chosen (the menu closes).
    Choose(MenuChoice),
}

impl ContextMenu {
    /// Open the menu for `look` at framebuffer pixel `at`. `site_rows` are
    /// the build menu's rows for the tile (from
    /// [`crate::render::snapshot::site_menu_at`]): its Deconstruct and
    /// Cancel rows get rows of their own, the rest sit under Build.
    pub fn open(
        look: &TileLook,
        at: (i32, i32),
        site_rows: &[crate::render::snapshot::SiteMenuRow],
    ) -> Self {
        let mut rows: Vec<(String, MenuChoice)> = Vec::new();
        let dark = look.dark();
        if !dark {
            if let Some(label) = use_label(look) {
                rows.push((label.to_string(), MenuChoice::Use));
            }
            for item in look.items.iter().rev() {
                let label = if item.count > 1 {
                    format!("Pick up {} x{}", item.name, item.count)
                } else {
                    format!("Pick up {}", item.name)
                };
                rows.push((label, MenuChoice::PickUp(item.id)));
            }
            for crew in &look.crew {
                rows.push((
                    format!("Inspect {}", crew.role),
                    MenuChoice::Inspect(crew.id),
                ));
            }
        } else if let Some(label) = use_label(look) {
            // In the dark you can still feel for a door or a switch.
            rows.push((label.to_string(), MenuChoice::Use));
        }
        let (up, down) = look.climb;
        for (can, label, choice) in [(up, "Climb up", true), (down, "Climb down", false)] {
            if can {
                rows.push((label.to_string(), MenuChoice::Climb(choice)));
            }
        }
        let mut builds = false;
        for row in site_rows {
            match row.command {
                PlayerCommand::PlaceSite {
                    action: crate::game::SiteAction::Build(_),
                } => builds = true,
                command => rows.push((row.label.clone(), MenuChoice::Site(command))),
            }
        }
        if builds {
            rows.push(("Build...".to_string(), MenuChoice::Build));
        }
        rows.push(("Detailed look".to_string(), MenuChoice::Look));
        Self {
            look: look.clone(),
            at,
            menu: MenuState::new(rows.len()),
            rows,
        }
    }

    /// A key: arrows move, Enter chooses, Esc closes.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuEffect {
        match self.menu.handle(input) {
            MenuAction::Activate(i) => self.choose(i),
            MenuAction::Close => MenuEffect::Close,
            MenuAction::None => MenuEffect::None,
        }
    }

    /// A click on row `row` (`None`: outside the menu, which closes it).
    pub fn click(&mut self, row: Option<usize>) -> MenuEffect {
        match row {
            Some(i) => self.choose(i),
            None => MenuEffect::Close,
        }
    }

    fn choose(&self, i: usize) -> MenuEffect {
        self.rows
            .get(i)
            .map_or(MenuEffect::None, |(_, c)| MenuEffect::Choose(c.clone()))
    }

    /// The menu's element: a dropdown with its top-left at `at` (the game
    /// loop moves it to stay on screen).
    pub fn element(&self) -> UiElement {
        UiElement::Menu {
            anchor: Anchor::TopLeft,
            x: self.at.0,
            y: self.at.1.max(0) as u32,
            title: self.look.tile_label(),
            rows: self.rows.iter().map(|(l, _)| l.clone()).collect(),
            dimmed: vec![false; self.rows.len()],
            selected: Some(self.menu.selected),
            size: 1600,
        }
    }
}

/// The effect of a menu choice for the player at `player`, on the menu's
/// tile. Unlike a left click, a near tile the player doesn't face turns
/// them and acts in one go: the choice was explicit.
pub fn apply_choice(choice: &MenuChoice, look: &TileLook, player: PlayerAt) -> ClickEffect {
    let (x, y) = (look.x, look.y);
    match choice {
        MenuChoice::Use => act(player, x, y, Span::Cone, use_tile(player, x, y), true),
        MenuChoice::PickUp(id) => act(
            player,
            x,
            y,
            Span::Cone,
            PlayerCommand::PickUp {
                item: *id,
                count: u16::MAX,
            },
            true,
        ),
        MenuChoice::Site(command) => act(player, x, y, Span::Ahead, *command, true),
        MenuChoice::Build => match reach(player, x, y, Span::Ahead) {
            Reach::InReach => ClickEffect::Build { face: None },
            Reach::Turn(dx, dy) => ClickEffect::Build {
                face: Some((dx, dy)),
            },
            Reach::TooFar(dir) => ClickEffect::Enqueue {
                commands: dir
                    .map(|(dx, dy)| PlayerCommand::Face { dx, dy })
                    .into_iter()
                    .collect(),
                message: Some(TOO_FAR),
            },
        },
        MenuChoice::Inspect(id) => ClickEffect::Look(LookScreen::inspect(look, *id)),
        MenuChoice::Climb(up) => ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Climb { up: *up }],
            message: None,
        },
        MenuChoice::Look => ClickEffect::Look(LookScreen::detailed(look)),
    }
}

/// The hover tooltip's lines for `look`. A dark tile shows only "Too dark
/// to see" (unless `lit`, lighting off, makes everything visible). With
/// `debug` (F3) the air, temperature, light, power network, coordinates
/// and grid follow, dark or not.
pub fn tooltip_lines(look: &TileLook, debug: bool, lit: bool) -> Vec<String> {
    let mut lines = if look.dark() && !lit {
        vec!["Too dark to see".to_string()]
    } else {
        seen_lines(look, lit)
    };
    if debug {
        lines.extend(debug_lines(look));
    }
    lines
}

/// What the player sees on the tile ([`tile_lines`]), then one line for
/// each level seen through its floor: "Below: Floor, Engineer", "2 levels
/// down: ...", or that it is too dark there (unless `lit`).
fn seen_lines(look: &TileLook, lit: bool) -> Vec<String> {
    let mut lines = tile_lines(look);
    let mut below = look.below.as_deref();
    let mut depth = 1;
    while let Some(b) = below {
        let at = match depth {
            1 => "Below".to_string(),
            n => format!("{n} levels down"),
        };
        let what = if b.dark() && !lit {
            "too dark to see".to_string()
        } else {
            tile_lines(b).join(", ")
        };
        lines.push(format!("{at}: {what}"));
        below = b.below.as_deref();
        depth += 1;
    }
    lines
}

/// What the player sees on the tile itself: its name and state, power, a
/// site, the decoration, crew and items.
fn tile_lines(look: &TileLook) -> Vec<String> {
    let mut lines = vec![look.tile_label()];
    let switched_off = matches!(look.state, Some(TileState::Machine { on: false }));
    if look.power_draw > 0 && !switched_off {
        lines.push(if look.powered { "Powered" } else { "No power" }.to_string());
    }
    if let Some(site) = &look.site {
        lines.push(format!("Construction: {site}"));
    }
    if let Some(deco) = &look.decoration {
        lines.push(deco.name.clone());
    }
    if look.player {
        lines.push("You".to_string());
    }
    for crew in &look.crew {
        lines.push(crew.role.to_string());
    }
    for item in &look.items {
        lines.push(if item.count > 1 {
            format!("{} x{}", item.name, item.count)
        } else {
            item.name.clone()
        });
    }
    lines
}

/// The F3 extras.
fn debug_lines(look: &TileLook) -> Vec<String> {
    let mut lines = Vec::new();
    match (look.pressure_pa, look.temperature_ck) {
        (Some(pa), Some(ck)) => lines.push(format!(
            "Air {:.1} kPa, {:.1} K",
            pa as f64 / 1000.0,
            f64::from(ck) / 100.0
        )),
        _ => lines.push("No air".to_string()),
    }
    lines.push(format!("Light {}/15", look.light));
    if let Some(net) = look.network {
        lines.push(format!(
            "Power network {}: supply {}, demand {}",
            net.index + 1,
            net.supply,
            net.demand
        ));
    }
    if look.power_draw > 0 {
        lines.push(format!("Draw {}", look.power_draw));
    }
    lines.push(format!(
        "Tile ({}, {}) on grid {}",
        look.x, look.y, look.grid.0
    ));
    lines
}

/// The detailed look (or crew inspect) window: a larger panel in the middle
/// of the screen. Esc, Enter or a click closes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookScreen {
    /// The window's title.
    pub title: String,
    /// Its lines.
    pub lines: Vec<String>,
}

impl LookScreen {
    /// The detailed look at a tile: what the tooltip says, plus what a left
    /// click does there.
    pub fn detailed(look: &TileLook) -> Self {
        if look.dark() {
            return Self {
                title: "Detailed look".to_string(),
                lines: vec!["Too dark to see".to_string()],
            };
        }
        let mut lines = seen_lines(look, false);
        let title = lines.remove(0);
        if let Some(label) = use_label(look) {
            lines.push(format!("Left click: {label}"));
        }
        if lines.is_empty() {
            lines.push("Nothing else to see".to_string());
        }
        Self { title, lines }
    }

    /// Inspect the crew member `id` on the tile: passive, they are not
    /// disturbed. ("Talk" comes later.)
    pub fn inspect(look: &TileLook, id: u64) -> Self {
        match look.crew.iter().find(|c| c.id == id) {
            Some(crew) if !look.dark() => Self {
                title: crew.role.to_string(),
                lines: vec![
                    format!("Role: {}", crew.role),
                    format!("Now: {}", crew.doing),
                ],
            },
            Some(_) => Self {
                title: "Inspect".to_string(),
                lines: vec!["Too dark to see".to_string()],
            },
            None => Self::detailed(look),
        }
    }

    /// A key: Esc or Enter closes.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuEffect {
        match input {
            StarstrataInput::Quit | StarstrataInput::Confirm => MenuEffect::Close,
            _ => MenuEffect::None,
        }
    }

    /// The window's element.
    pub fn element(&self, win_w: u32, win_h: u32) -> UiElement {
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: format!("{} (Esc: close)", self.title),
            rows: self.lines.clone(),
            dimmed: vec![false; self.lines.len()],
            selected: None,
            size: 1800,
        }
    }
}

/// The tooltip element: a text block in the bottom-right corner.
pub fn tooltip_element(lines: Vec<String>, win_w: u32, win_h: u32) -> UiElement {
    UiElement::TextBlock {
        anchor: Anchor::BottomRight,
        x: win_w.saturating_sub(10) as i32,
        y: win_h.saturating_sub(10),
        lines,
        size: 1600,
    }
}

/// The hover outline element for view-grid tile `(x, y)`.
pub fn outline_element(x: u16, y: u16) -> UiElement {
    UiElement::TileOutline {
        x: u32::from(x),
        y: u32::from(y),
        color: (255, 230, 120, 230),
    }
}

/// A window pixel `(wx, wy)` as a framebuffer pixel, for a `win`-sized
/// window drawn from an `fb`-sized framebuffer (stretched to fill it).
pub fn window_to_framebuffer(wx: f64, wy: f64, win: (u32, u32), fb: (u32, u32)) -> (f32, f32) {
    let sx = f64::from(fb.0) / f64::from(win.0.max(1));
    let sy = f64::from(fb.1) / f64::from(win.1.max(1));
    ((wx * sx) as f32, (wy * sy) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    fn at(x: u16, y: u16, facing: Heading) -> PlayerAt {
        PlayerAt { x, y, facing }
    }

    #[test]
    fn reach_cone_turn_and_far() {
        let p = at(10, 10, Heading::S);
        assert_eq!(reach(p, 10, 10, Span::Cone), Reach::InReach);
        assert_eq!(reach(p, 11, 11, Span::Cone), Reach::InReach);
        assert_eq!(reach(p, 11, 10, Span::Cone), Reach::Turn(1, 0));
        assert_eq!(reach(p, 10, 9, Span::Cone), Reach::Turn(0, -1));
        // Behind-left diagonal: turning left brings it into the cone.
        assert_eq!(reach(p, 9, 9, Span::Cone), Reach::Turn(-1, 0));
        assert_eq!(reach(p, 10, 14, Span::Cone), Reach::TooFar(None));
        assert_eq!(reach(p, 15, 11, Span::Cone), Reach::TooFar(Some((1, 0))));
    }

    #[test]
    fn reach_ahead_only_for_building() {
        let p = at(10, 10, Heading::S);
        assert_eq!(reach(p, 10, 11, Span::Ahead), Reach::InReach);
        assert_eq!(reach(p, 9, 10, Span::Ahead), Reach::Turn(-1, 0));
        assert!(matches!(reach(p, 11, 11, Span::Ahead), Reach::TooFar(_)));
        assert!(matches!(reach(p, 10, 10, Span::Ahead), Reach::TooFar(_)));
    }

    /// Demo scene, player north of the door at (103, 93) at `(x, y)`.
    fn door_look(engine: &mut GameEngine) -> TileLook {
        engine.look_at(103, 93).expect("door")
    }

    #[test]
    fn left_click_door_in_reach_uses_it() {
        let mut engine = GameEngine::new_demo_scene();
        let look = door_look(&mut engine);
        let effect = left_click(&look, at(102, 92, Heading::S));
        assert_eq!(
            effect,
            ClickEffect::Enqueue {
                commands: vec![PlayerCommand::UseTile { dx: 1, dy: 1 }],
                message: None
            }
        );
    }

    #[test]
    fn left_click_near_unfaced_door_only_turns() {
        let mut engine = GameEngine::new_demo_scene();
        let look = door_look(&mut engine);
        let effect = left_click(&look, at(102, 93, Heading::N));
        assert_eq!(
            effect,
            ClickEffect::Enqueue {
                commands: vec![PlayerCommand::Face { dx: 1, dy: 0 }],
                message: None
            }
        );
    }

    #[test]
    fn left_click_far_door_turns_and_says_too_far() {
        let mut engine = GameEngine::new_demo_scene();
        let look = door_look(&mut engine);
        let effect = left_click(&look, at(103, 80, Heading::W));
        assert_eq!(
            effect,
            ClickEffect::Enqueue {
                commands: vec![PlayerCommand::Face { dx: 0, dy: 1 }],
                message: Some(TOO_FAR)
            }
        );
    }

    #[test]
    fn left_click_item_picks_up_and_wall_opens_a_look() {
        let mut engine = GameEngine::new_demo_scene();
        let wrench = engine.look_at(70, 90).expect("wrench tile");
        match left_click(&wrench, at(70, 89, Heading::S)) {
            ClickEffect::Enqueue { commands, .. } => {
                assert!(matches!(commands[..], [PlayerCommand::PickUp { .. }]))
            }
            other => panic!("expected a pick-up, got {other:?}"),
        }
        let wall = engine.look_at(64, 72).expect("the station's corner wall");
        assert!(matches!(
            left_click(&wall, at(1, 1, Heading::S)),
            ClickEffect::Look(_)
        ));
    }

    #[test]
    fn context_menu_rows_for_a_door() {
        let mut engine = GameEngine::new_demo_scene();
        let look = door_look(&mut engine);
        let rows = crate::render::snapshot::site_menu_at(&mut engine, 103, 93);
        let menu = ContextMenu::open(&look, (5, 5), &rows);
        let labels: Vec<&str> = menu.rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels.first(), Some(&"Open"));
        assert!(labels.contains(&"Deconstruct"));
        assert_eq!(labels.last(), Some(&"Detailed look"));
    }

    #[test]
    fn menu_use_turns_and_acts_in_one_go() {
        let mut engine = GameEngine::new_demo_scene();
        let look = door_look(&mut engine);
        let effect = apply_choice(&MenuChoice::Use, &look, at(102, 93, Heading::N));
        assert_eq!(
            effect,
            ClickEffect::Enqueue {
                commands: vec![
                    PlayerCommand::Face { dx: 1, dy: 0 },
                    PlayerCommand::UseTile { dx: 1, dy: 0 }
                ],
                message: None
            }
        );
        // Enqueued together, they open the door in one tick.
        let player = engine.player().unwrap();
        engine
            .ecs
            .entity_mut(player)
            .insert((crate::game::Position::primary(102, 93), Heading::N));
        if let ClickEffect::Enqueue { commands, .. } = effect {
            for c in commands {
                engine.enqueue(c);
            }
        }
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true })
        );
    }

    #[test]
    fn tooltip_names_state_and_hides_in_the_dark() {
        let mut engine = GameEngine::new_demo_scene();
        let mut look = door_look(&mut engine);
        look.light = 10;
        assert_eq!(tooltip_lines(&look, false, false)[0], "Door (closed)");
        look.light = 0;
        assert_eq!(tooltip_lines(&look, false, false), vec!["Too dark to see"]);
        assert_eq!(tooltip_lines(&look, false, true)[0], "Door (closed)");
        let debug = tooltip_lines(&look, true, false);
        assert!(debug.iter().any(|l| l.starts_with("Tile (103, 93)")));
    }

    #[test]
    fn window_pixels_scale_to_the_framebuffer() {
        assert_eq!(
            window_to_framebuffer(400.0, 300.0, (1600, 1200), (800, 600)),
            (200.0, 150.0)
        );
    }
}
