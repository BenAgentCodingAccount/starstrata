//! The right-click menu: its rows for a looked-at tile ([`ContextMenu`])
//! and what choosing one does ([`apply_choice`]).

use super::order_menu::stack;
use super::*;
use crate::game::view::{Fallen, TileItem};
use crate::render::input::StarstrataInput;
use crate::render::ui::{with_key, Anchor, MenuAction, MenuLook, MenuState, UiElement};

/// The row for changing a machine's parts.
pub const PARTS: &str = "Change its parts...";

/// One choice in the right-click menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuChoice {
    /// The tile's default use.
    Use,
    /// Pick up the stack with this id.
    PickUp(u64),
    /// Open the container with this id (a box on the floor, the tile's
    /// storage unit) in the inventory.
    Open(u64),
    /// Open the build menu for the tile.
    Build,
    /// Deconstruct the tile, or cancel its site (the command to enqueue).
    Site(PlayerCommand),
    /// Inspect the crew member with this id.
    Inspect(u64),
    /// Treat the person `patient` with the held item `item`.
    Treat { patient: u64, item: u64 },
    /// Read the person with this id with the held health analyzer.
    Scan(u64),
    /// Take hold of the person or item with this id and pull it.
    Pull(u64),
    /// Let go of what is pulled.
    StopPull,
    /// Throw the body or item with this id into the space beside the player.
    ThrowOut(u64),
    /// Hang the held blood bag or bottle with this id on the IV stand.
    HangIv(u64),
    /// Hook the person with this id up to the IV beside them (`true`), or
    /// unhook them.
    HookIv { patient: u64, hook: bool },
    /// Do a surgery step on the person with this id: start `start`, or
    /// the next step of the operation under way.
    Operate {
        patient: u64,
        start: Option<(
            crate::game::medical::OperationKind,
            crate::game::medical::Organ,
        )>,
    },
    /// Have the sleeper inject its occupant with a dose of this reagent.
    SleeperInject(crate::game::medical::Reagent),
    /// Climb the ladder the player stands on, up (`true`) or down.
    Climb(bool),
    /// The window of what lies there and in the containers there.
    Things,
    /// The window of what lies under the floor.
    UnderFloor,
    /// Choose other parts for the machine there.
    Parts,
    /// Set how it goes by the signal wire under it.
    WireRule,
    /// The Health page of the person with this id.
    Orders(u64),
    /// Show what the fallen person with this id has.
    LookThrough(u64),
    /// Take `item`, or everything, off the fallen person `from`.
    Loot { from: u64, item: Option<u64> },
    /// Put what is held (`item`) down at this point, in tiles.
    PutDown { item: u64, on: Point },
    /// The detailed look window.
    Look,
}

/// A point of the world, in 1/64 tiles.
pub type Point = (i32, i32);

/// The row that shows what lies on a tile and in its containers.
pub(super) const THINGS: &str = "What is here";
/// The row that shows what lies under the floor.
pub(super) const UNDER_FLOOR: &str = "Look under the floor";
/// The row for how a thing goes by its signal wire.
pub(super) const WIRE_RULE: &str = "Signal wire...";

/// The row for what is ordered done to `name`'s body.
pub(super) fn medical_label(name: &str) -> String {
    format!("Medical orders: {name}...")
}

/// The row that takes all someone fallen has.
pub(super) const TAKE_ALL: &str = "Everything";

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
    /// The fallen there whose things can be taken.
    fallen: Vec<Fallen>,
    /// Its heading: the tile, or whose things are shown.
    title: String,
}

/// What the player holds in the active hand, for the menu's rows on
/// people: an item to treat them with, or a health analyzer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldTool {
    /// The item's `PersistId`.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// It treats: medicine to give or wound care.
    pub treats: bool,
    /// It treats hunger: food.
    pub feeds: bool,
    /// It is a health analyzer.
    pub scans: bool,
    /// It hangs on an IV stand: a blood bag or a bottle.
    pub hangs: bool,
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
            if let Some(unit) = look.storage {
                let label = format!("Open {}", look.tile_name.to_lowercase());
                rows.push((label, MenuChoice::Open(unit)));
            }
            for item in look.items.iter().rev().filter(|i| i.container) {
                rows.push((format!("Open {}", item.name), MenuChoice::Open(item.id)));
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
        // Climbing is felt for, like a switch, so it stays in the dark;
        // building and sites need to see the tile.
        let mut builds = false;
        for row in site_rows.iter().filter(|_| !dark) {
            match row.command {
                PlayerCommand::PlaceSite { action }
                    if action.is_build()
                        || matches!(
                            action,
                            crate::game::SiteAction::Mount { .. } | crate::game::SiteAction::Lay(_)
                        ) =>
                {
                    builds = true
                }
                // A repair says what it takes, and when that is missing.
                command @ PlayerCommand::PlaceSite {
                    action:
                        crate::game::SiteAction::Repair(_) | crate::game::SiteAction::RepairObject(_),
                } => {
                    let needs = if row.affordable { "" } else { "needs " };
                    let label = format!("{} ({needs}{})", row.label, row.cost);
                    rows.push((label, MenuChoice::Site(command)));
                }
                command => rows.push((row.label.clone(), MenuChoice::Site(command))),
            }
        }
        if builds {
            rows.push(("Build...".to_string(), MenuChoice::Build));
        }
        if let (Some(patient), Some(hooked), false) = (look.lying, look.iv, dark) {
            let label = if hooked {
                "Unhook the IV"
            } else {
                "Hook up the IV"
            };
            let choice = MenuChoice::HookIv {
                patient,
                hook: !hooked,
            };
            rows.push((label.to_string(), choice));
        }
        rows.push(("Detailed look".to_string(), MenuChoice::Look));
        Self {
            look: look.clone(),
            at,
            menu: MenuState::new(rows.len()),
            rows,
            fallen: Vec::new(),
            title: look.tile_label(),
        }
    }

    /// Add rows for using `held` on each crew member on the tile (Treat
    /// with it, or Scan), before Detailed look. Nothing in the dark.
    pub fn with_held(mut self, held: Option<&HeldTool>) -> Self {
        let Some(held) = held.filter(|_| !self.look.dark()) else {
            return self;
        };
        let mut rows = Vec::new();
        if held.hangs && self.look.tile == crate::game::world::TileKind::IvStand {
            let label = format!("Hang {} on the IV stand", held.name);
            rows.push((label, MenuChoice::HangIv(held.id)));
        }
        for crew in &self.look.crew {
            if held.treats {
                let choice = MenuChoice::Treat {
                    patient: crew.id,
                    item: held.id,
                };
                let label = match held.feeds {
                    true => format!("Feed {} the {}", crew.role, held.name),
                    false => format!("Treat {} with {}", crew.role, held.name),
                };
                rows.push((label, choice));
            }
            if held.scans {
                rows.push((format!("Scan {}", crew.role), MenuChoice::Scan(crew.id)));
            }
        }
        let at = self.rows.len().saturating_sub(1);
        self.rows.splice(at..at, rows);
        self.menu = MenuState::new(self.rows.len());
        self
    }

    /// Add Pull rows for each person and loose item on the tile, before
    /// Detailed look; the one already pulled (`pulling`, a `PersistId`)
    /// gets "Stop pulling" instead. Nothing in the dark.
    pub fn with_pull(mut self, pulling: Option<u64>) -> Self {
        if self.look.dark() {
            return self;
        }
        let crew = self.look.crew.iter().map(|c| (c.id, c.role.to_string()));
        let items = self.look.items.iter().rev().map(|i| (i.id, i.name.clone()));
        let rows: Vec<(String, MenuChoice)> = crew
            .chain(items)
            .map(|(id, name)| match pulling == Some(id) {
                true => (format!("Stop pulling {name}"), MenuChoice::StopPull),
                false => (format!("Pull {name}"), MenuChoice::Pull(id)),
            })
            .collect();
        let at = self.rows.len().saturating_sub(1);
        self.rows.splice(at..at, rows);
        self.menu = MenuState::new(self.rows.len());
        self
    }

    /// Add a row for each of the bodies and things there the player could
    /// throw into space (`out`: name and id), before Detailed look.
    pub fn with_throw_out(mut self, out: Vec<(String, u64)>) -> Self {
        let row = |(name, id)| (format!("Throw {name} into space"), MenuChoice::ThrowOut(id));
        let at = self.rows.len().saturating_sub(1);
        self.rows.splice(at..at, out.into_iter().map(row));
        self.menu = MenuState::new(self.rows.len());
        self
    }

    /// Add the row for putting `held` down at the point it was opened at,
    /// before Detailed look.
    pub fn with_put_down(mut self, held: Option<(TileItem, (f32, f32))>) -> Self {
        if let Some((item, on)) = held {
            let fine = |v: f32| (v * 64.0).floor() as i32;
            let choice = MenuChoice::PutDown {
                item: item.id,
                on: (fine(on.0), fine(on.1)),
            };
            let at = self.rows.len().saturating_sub(1);
            let label = format!("Put down {} here", stack(&item.name, item.count));
            self.rows.insert(at, (label, choice));
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// Add a row for each of the `fallen` on the tile, to take what they
    /// have, before Detailed look. Nothing in the dark.
    pub fn with_fallen(mut self, fallen: Vec<Fallen>) -> Self {
        if self.look.dark() {
            return self;
        }
        let row = |f: &Fallen| {
            let label = format!("Take from {}...", f.name);
            (label, MenuChoice::LookThrough(f.id))
        };
        let at = self.rows.len().saturating_sub(1);
        self.rows.splice(at..at, fallen.iter().map(row));
        self.menu = MenuState::new(self.rows.len());
        self.fallen = fallen;
        self
    }

    /// Show what the fallen person `id` has, in place of the other rows.
    fn look_through(&mut self, id: u64) {
        let Some(fallen) = self.fallen.iter().find(|f| f.id == id) else {
            return;
        };
        self.title = format!("Take from {}", fallen.name);
        let row = |item, label| (label, MenuChoice::Loot { from: id, item });
        let each = fallen.items.iter();
        let each = each.map(|i| row(Some(i.id), stack(&i.name, i.count)));
        self.rows = std::iter::once(row(None, TAKE_ALL.to_string()))
            .chain(each)
            .collect();
        self.menu = MenuState::new(self.rows.len());
    }

    /// `choice` was carried out: whether to stay open, to take something
    /// else off the same person. What was taken leaves the list.
    pub fn stays_after(&mut self, choice: &MenuChoice) -> bool {
        if !matches!(choice, MenuChoice::Loot { item: Some(_), .. }) {
            return false;
        }
        let selected = self.menu.selected;
        self.rows.retain(|(_, c)| c != choice);
        self.menu = MenuState::new(self.rows.len());
        self.menu.selected = selected.min(self.rows.len().saturating_sub(1));
        self.rows.len() > 1
    }

    /// Add the `jobs` there to do by hand
    /// ([`GameEngine::jobs_by_hand`](crate::game::GameEngine::jobs_by_hand)),
    /// before all else. Nothing in the dark.
    pub fn with_jobs(mut self, jobs: Vec<(String, PlayerCommand)>) -> Self {
        if !self.look.dark() {
            let rows = jobs.into_iter();
            let rows = rows.map(|(label, command)| (label, MenuChoice::Site(command)));
            self.rows.splice(0..0, rows);
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// Add the row for changing the parts of what is there, when it `has`
    /// sockets, before Detailed look.
    pub fn with_parts(mut self, has: bool) -> Self {
        if has && !self.look.dark() {
            let at = self.rows.len().saturating_sub(1);
            self.rows.insert(at, (PARTS.to_string(), MenuChoice::Parts));
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// Add the row for the window of what lies there, before Detailed look,
    /// when `any` does.
    pub fn with_things(mut self, any: bool) -> Self {
        if any {
            let at = self.rows.len().saturating_sub(1);
            self.rows
                .insert(at, (THINGS.to_string(), MenuChoice::Things));
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// Add the row for the window of what lies under the floor, before
    /// Detailed look, when there is something to `see`.
    pub fn with_under_floor(mut self, see: bool) -> Self {
        if see && !self.look.dark() {
            let at = self.rows.len().saturating_sub(1);
            let row = (UNDER_FLOOR.to_string(), MenuChoice::UnderFloor);
            self.rows.insert(at, row);
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// Add a row for the medical orders of each of the `people` there (id
    /// and name), before Detailed look. Nothing in the dark.
    pub fn with_patients(mut self, people: Vec<(u64, String)>) -> Self {
        if !self.look.dark() {
            let at = self.rows.len().saturating_sub(1);
            let row = |(id, name): (u64, String)| (medical_label(&name), MenuChoice::Orders(id));
            self.rows.splice(at..at, people.into_iter().map(row));
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// Add the row for how it goes by its signal wire, when one runs
    /// `under` it.
    pub fn with_wire_rule(mut self, under: bool) -> Self {
        if under && !self.look.dark() {
            let at = self.rows.len().saturating_sub(1);
            let row = (WIRE_RULE.to_string(), MenuChoice::WireRule);
            self.rows.insert(at, row);
            self.menu = MenuState::new(self.rows.len());
        }
        self
    }

    /// On a powered sleeper with someone in it, add an "Inject <name>" row
    /// for each reagent it gives (`stock`: each reagent and its name),
    /// before Detailed look.
    pub fn with_sleeper(mut self, stock: &[(crate::game::medical::Reagent, String)]) -> Self {
        let look = &self.look;
        let sleeper = look.tile == crate::game::world::TileKind::Sleeper;
        if !sleeper || look.dark() || look.lying.is_none() || !look.powered {
            return self;
        }
        let rows = stock.iter().map(|(reagent, name)| {
            (
                format!("Inject {name}"),
                MenuChoice::SleeperInject(*reagent),
            )
        });
        let at = self.rows.len().saturating_sub(1);
        self.rows.splice(at..at, rows);
        self.menu = MenuState::new(self.rows.len());
        self
    }

    /// For whoever lies here, add a row per surgery option of the held
    /// item (`options`, from `GameEngine::surgery_options`), before
    /// Detailed look.
    pub fn with_surgery(
        mut self,
        options: &[crate::game::medical::surgery::SurgeryOption],
    ) -> Self {
        let Some(patient) = self.look.lying.filter(|_| !self.look.dark()) else {
            return self;
        };
        let rows = options.iter().map(|o| {
            let label = crate::render::medical_text::surgery_label(o);
            let start = o.start;
            (label, MenuChoice::Operate { patient, start })
        });
        let at = self.rows.len().saturating_sub(1);
        self.rows.splice(at..at, rows);
        self.menu = MenuState::new(self.rows.len());
        self
    }

    /// A key: arrows move, Enter chooses, Esc closes.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuEffect {
        if let StarstrataInput::SlotKey(n) = input {
            return self.choose(usize::from(n));
        }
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

    fn choose(&mut self, i: usize) -> MenuEffect {
        if let Some(&(_, MenuChoice::LookThrough(id))) = self.rows.get(i) {
            self.look_through(id);
            return MenuEffect::None;
        }
        self.rows
            .get(i)
            .map_or(MenuEffect::None, |(_, c)| MenuEffect::Choose(c.clone()))
    }

    /// The menu's element: a dropdown with its top-left at `at` (the game
    /// loop moves it to stay on screen).
    pub fn element(&self) -> UiElement {
        let rows = self.rows.iter().enumerate();
        UiElement::Menu {
            anchor: Anchor::TopLeft,
            x: self.at.0,
            y: self.at.1.max(0) as u32,
            title: self.title.clone(),
            rows: rows.map(|(i, (l, _))| with_key(l, i)).collect(),
            dimmed: vec![false; self.rows.len()],
            selected: Some(self.menu.selected),
            size: 1600,
            closable: false,
            look: MenuLook::List,
            hint: String::new(),
        }
    }
}

/// The effect of a menu choice for the player at `player`, on the menu's
/// tile. Unlike a left click, a near tile the player doesn't face turns
/// them and acts in one go: the choice was explicit.
pub fn apply_choice(choice: &MenuChoice, look: &TileLook, player: PlayerAt) -> ClickEffect {
    let (x, y) = (look.x, look.y);
    match choice {
        MenuChoice::Use if look.tile_use == crate::game::defs::Use::Scan => {
            super::read_scanner(look, player)
        }
        MenuChoice::Use => {
            let used = act(player, x, y, Span::Cone, use_tile(player, x, y));
            super::from_its_side(look, player, used)
        }
        MenuChoice::PickUp(id) => act(
            player,
            x,
            y,
            Span::Cone,
            PlayerCommand::PickUp {
                item: *id,
                count: u16::MAX,
            },
        ),
        MenuChoice::Open(id) => {
            let open = open_container(player, x, y, *id);
            // A box on the floor there has no sides.
            if look.storage == Some(*id) {
                return super::from_its_side(look, player, open);
            }
            open
        }
        MenuChoice::Site(command) => act(player, x, y, Span::Ahead, *command),
        MenuChoice::Build | MenuChoice::Parts => match reach(player, x, y, Span::Ahead) {
            near @ (Reach::InReach | Reach::Turn(..)) => {
                let face = match near {
                    Reach::Turn(dx, dy) => Some((dx, dy)),
                    _ => None,
                };
                match choice {
                    MenuChoice::Parts => ClickEffect::Parts { face },
                    _ => ClickEffect::Build { face },
                }
            }
            Reach::TooFar(dir) => ClickEffect::Enqueue {
                commands: dir
                    .map(|(dx, dy)| PlayerCommand::Face { dx, dy })
                    .into_iter()
                    .collect(),
                message: Some(TOO_FAR),
            },
        },
        MenuChoice::Inspect(id) => ClickEffect::Look(LookScreen::inspect(look, *id)),
        MenuChoice::Treat { patient, item } => beside(
            player,
            x,
            y,
            ClickEffect::Treat {
                patient: *patient,
                item: *item,
            },
        ),
        MenuChoice::Scan(id) => beside(player, x, y, ClickEffect::Scan(*id)),
        MenuChoice::ThrowOut(id) => beside(
            player,
            x,
            y,
            ClickEffect::Enqueue {
                commands: vec![PlayerCommand::ThrowOut { target: *id }],
                message: None,
            },
        ),
        MenuChoice::Pull(id) => beside(
            player,
            x,
            y,
            ClickEffect::Enqueue {
                commands: vec![PlayerCommand::Pull { target: Some(*id) }],
                message: None,
            },
        ),
        MenuChoice::HangIv(item) => {
            let (dx, dy) = offset(player, x, y);
            let hang = PlayerCommand::HangIv {
                item: *item,
                dx,
                dy,
            };
            beside(player, x, y, enqueue(hang))
        }
        MenuChoice::Operate { patient, start } => {
            let command = PlayerCommand::Operate {
                patient: *patient,
                start: *start,
            };
            beside(player, x, y, enqueue(command))
        }
        MenuChoice::SleeperInject(reagent) => {
            let (dx, dy) = offset(player, x, y);
            let command = PlayerCommand::SleeperInject {
                dx,
                dy,
                reagent: *reagent,
            };
            beside(player, x, y, enqueue(command))
        }
        MenuChoice::HookIv { patient, hook } => {
            let command = PlayerCommand::HookIv {
                patient: *patient,
                hook: *hook,
            };
            beside(player, x, y, enqueue(command))
        }
        MenuChoice::PutDown { item, on } => {
            let tiles = |v: i32| v as f32 / 64.0;
            super::put_down(*item, (tiles(on.0), tiles(on.1)), player)
        }
        MenuChoice::Loot { from, item } => {
            let command = PlayerCommand::Loot {
                from: *from,
                item: *item,
            };
            beside(player, x, y, enqueue(command))
        }
        // The menu shows it itself.
        MenuChoice::LookThrough(_) => ClickEffect::None,
        MenuChoice::StopPull => ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Pull { target: None }],
            message: None,
        },
        MenuChoice::Climb(up) => ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Climb { up: *up }],
            message: None,
        },
        MenuChoice::Things => ClickEffect::Things,
        MenuChoice::UnderFloor => ClickEffect::UnderFloor,
        MenuChoice::WireRule => ClickEffect::WireRule,
        MenuChoice::Orders(id) => ClickEffect::MedicalOrders(*id),
        MenuChoice::Look => ClickEffect::Look(LookScreen::detailed(look)),
    }
}

/// `effect` when tile `(x, y)` is beside the player (or theirs), any way
/// they face: treating and scanning reach a person all round. Farther,
/// the player turns towards it and is told it is too far.
pub(super) fn beside(player: PlayerAt, x: u16, y: u16, effect: ClickEffect) -> ClickEffect {
    let dx = i32::from(x) - i32::from(player.x);
    let dy = i32::from(y) - i32::from(player.y);
    if dx.abs() <= 1 && dy.abs() <= 1 {
        return effect;
    }
    ClickEffect::Enqueue {
        commands: super::toward(dx, dy)
            .map(|(dx, dy)| PlayerCommand::Face { dx, dy })
            .into_iter()
            .collect(),
        message: Some(TOO_FAR),
    }
}

/// Enqueue `command`, with nothing to say.
fn enqueue(command: PlayerCommand) -> ClickEffect {
    ClickEffect::Enqueue {
        commands: vec![command],
        message: None,
    }
}

/// The offset of tile `(x, y)` from the player (clamped; a far tile is
/// refused before its offset matters).
fn offset(player: PlayerAt, x: u16, y: u16) -> (i8, i8) {
    let d = |to: u16, from: u16| (i32::from(to) - i32::from(from)).clamp(-127, 127) as i8;
    (d(x, player.x), d(y, player.y))
}
