//! The build screen: what can be built or taken down on the faced tile, and
//! the hint shown while a site is worked.

use super::*;

/// Effect of handling one input in the build screen.
///
/// Returned by [`BuildScreen::handle`] and applied by the graphics loop in
/// `src/main.rs`: `Close` closes the screen, `Enqueue` queues a player
/// command and closes the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildEffect {
    /// No action taken.
    None,
    /// Screen should close.
    Close,
    /// Enqueue the given player command and close the screen.
    Enqueue(crate::game::world::PlayerCommand),
    /// Show a transient message to the player.
    Message(String),
}

/// The build menu: a menu over [`crate::render::snapshot::SiteMenuRow`] for
/// the tile the player faces.
///
/// Built like [`PickUpScreen`]: arrows and digits move the selection, Enter
/// confirms, Escape closes. Confirming an affordable row enqueues its command
/// and closes; confirming an unaffordable row does nothing and leaves the
/// screen open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildScreen {
    /// The build menu and its selection.
    pub menu: MenuState,
    /// The rows the menu is built over (kept so affordability can be
    /// re-rendered while the screen is open).
    pub rows: Vec<crate::render::snapshot::SiteMenuRow>,
    /// The row R turned, and which way.
    turned: Option<(usize, crate::game::world::Heading)>,
}

impl BuildScreen {
    /// Open the build screen on `rows`, selecting row 0.
    pub fn open(rows: &[crate::render::snapshot::SiteMenuRow]) -> Self {
        Self {
            menu: MenuState::new(rows.len()),
            rows: rows.to_vec(),
            turned: None,
        }
    }

    /// What the picked row places.
    pub fn action(&self) -> Option<crate::game::construction::SiteAction> {
        match self.rows.get(self.menu.selected)?.command {
            crate::game::world::PlayerCommand::PlaceSite { action } => Some(action),
            _ => None,
        }
    }

    /// The way R turned what is picked; `None` as it sits by itself.
    pub fn turned(&self) -> Option<crate::game::world::Heading> {
        let of_row = self.turned.filter(|t| t.0 == self.menu.selected);
        of_row.map(|t| t.1)
    }

    /// Turn what is picked that way.
    pub fn turn(&mut self, to: Option<crate::game::world::Heading>) {
        self.turned = to.map(|heading| (self.menu.selected, heading));
    }

    /// The picked row's command, for something turned that way if it was.
    fn command(&self) -> crate::game::world::PlayerCommand {
        use crate::game::world::PlayerCommand as C;
        match (self.rows[self.menu.selected].command, self.turned()) {
            (C::PlaceSite { action }, Some(facing)) => C::PlaceTurned { action, facing },
            (command, _) => command,
        }
    }

    /// Handle one input, returning the effect to apply.
    pub fn handle(&mut self, input: StarstrataInput) -> BuildEffect {
        // Keep the menu length in sync with the rows and clamp the selection.
        self.menu.len = self.rows.len();
        if self.menu.len == 0 {
            self.menu.selected = 0;
            return BuildEffect::Close;
        } else if self.menu.selected >= self.menu.len {
            self.menu.selected = self.menu.len - 1;
        }

        match input {
            StarstrataInput::Confirm => {
                let row = &self.rows[self.menu.selected];
                if row.affordable {
                    BuildEffect::Enqueue(self.command())
                } else {
                    // Unaffordable: do nothing, screen stays open.
                    BuildEffect::None
                }
            }
            StarstrataInput::Back => BuildEffect::Close,
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                BuildEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                let n = n as usize;
                if n < self.rows.len() {
                    self.menu.selected = n;
                }
                BuildEffect::None
            }
            _ => BuildEffect::None,
        }
    }

    /// Under the rows: the keys, or all that what is picked takes when its
    /// row has no room for it.
    fn hint(&self) -> String {
        let cost = self.rows.get(self.menu.selected).map(|row| &row.cost);
        match cost.filter(|cost| short_cost(cost) != **cost) {
            Some(cost) => cost.clone(),
            None => "Enter: place    R: turn    Esc: close".to_string(),
        }
    }

    /// Build the UI elements for this screen: the build menu.
    pub fn elements(&self, win_w: u32, win_h: u32) -> Vec<crate::render::ui::UiElement> {
        let formatted_rows: Vec<super::widgets::Rich> = self
            .rows
            .iter()
            .map(|row| format!("{}\t{}", row.label, short_cost(&row.cost)).into())
            .collect();
        let dimmed: Vec<bool> = self.rows.iter().map(|row| !row.affordable).collect();
        let selected = if self.rows.is_empty() {
            None
        } else {
            Some(self.menu.selected)
        };
        vec![UiElement::Menu {
            anchor: Anchor::Center,
            // Left of the person, whose tile in front shows what is picked.
            x: (win_w / 4) as i32,
            y: win_h / 2,
            title: "Build".to_string(),
            rows: formatted_rows,
            dimmed,
            selected,
            size: 1500,
            closable: true,
            look: MenuLook::List,
            hint: self.hint(),
        }]
    }
}

/// The most kinds of item a row names.
const KINDS: usize = 3;

/// `cost` ("2 Steel Sheet + 1 Machine Parts") with the kinds past the first
/// few only counted: one long row would make the screen cover the person.
fn short_cost(cost: &str) -> String {
    let kinds: Vec<&str> = cost.split(" + ").collect();
    if kinds.len() <= KINDS {
        return cost.to_string();
    }
    let (named, more) = kinds.split_at(KINDS - 1);
    format!("{} + {} more", named.join(" + "), more.len())
}

/// Returns the on-screen hint text for a `PlaceSite` command, or `None` for
/// any other command. This is a pure function for testability.
pub fn build_hint(command: &crate::game::world::PlayerCommand) -> Option<String> {
    match command {
        crate::game::world::PlayerCommand::PlaceSite { action }
        | crate::game::world::PlayerCommand::PlaceTurned { action, .. } => match action {
            crate::game::construction::SiteAction::Build(_)
            | crate::game::construction::SiteAction::BuildMaterial(_)
            | crate::game::construction::SiteAction::BuildObject(_)
            | crate::game::construction::SiteAction::Mount { .. }
            | crate::game::construction::SiteAction::Lay(_) => {
                Some("Building… stand still (moving pauses, E resumes)".to_string())
            }
            crate::game::construction::SiteAction::Repair(_)
            | crate::game::construction::SiteAction::RepairObject(_) => {
                Some("Repairing… stand still (moving pauses, E resumes)".to_string())
            }
            crate::game::construction::SiteAction::Deconstruct
            | crate::game::construction::SiteAction::Unmount { .. }
            | crate::game::construction::SiteAction::TakeUp(_) => {
                Some("Deconstructing… stand still (moving pauses, E resumes)".to_string())
            }
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall_row() -> crate::render::snapshot::SiteMenuRow {
        crate::render::snapshot::SiteMenuRow {
            label: "Wall".to_string(),
            cost: "1 Steel Sheet".to_string(),
            affordable: true,
            command: crate::game::world::PlayerCommand::PlaceSite {
                action: crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Wall,
                ),
            },
        }
    }

    fn unaffordable_machine_row() -> crate::render::snapshot::SiteMenuRow {
        crate::render::snapshot::SiteMenuRow {
            label: "Machine".to_string(),
            cost: "1 Machine Parts".to_string(),
            affordable: false,
            command: crate::game::world::PlayerCommand::PlaceSite {
                action: crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Machine,
                ),
            },
        }
    }

    #[test]
    fn a_long_cost_is_short_in_its_row() {
        assert_eq!(short_cost("1 A + 2 B + 3 C"), "1 A + 2 B + 3 C");
        assert_eq!(short_cost("1 A + 2 B + 3 C + 4 D"), "1 A + 2 B + 2 more");
    }

    #[test]
    fn build_screen_enter_affordable_enqueues_and_closes() {
        let mut screen = BuildScreen::open(&[wall_row()]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Enqueue(crate::game::world::PlayerCommand::PlaceSite {
                action: crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Wall,
                ),
            })
        );
    }

    #[test]
    fn build_screen_enter_unaffordable_does_nothing() {
        let mut screen = BuildScreen::open(&[unaffordable_machine_row()]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::None,
            "unaffordable row does nothing"
        );
        // Screen stays open: selection unchanged.
        assert_eq!(screen.menu.selected, 0);
    }

    #[test]
    fn build_screen_escape_closes() {
        let mut screen = BuildScreen::open(&[wall_row()]);
        assert_eq!(screen.handle(StarstrataInput::Back), BuildEffect::Close);
    }

    #[test]
    fn build_screen_digits_select_rows() {
        let rows = vec![
            wall_row(),
            crate::render::snapshot::SiteMenuRow {
                label: "Door".to_string(),
                cost: "2 Steel Sheet".to_string(),
                affordable: true,
                command: crate::game::world::PlayerCommand::PlaceSite {
                    action: crate::game::construction::SiteAction::Build(
                        crate::game::construction::Structure::Door,
                    ),
                },
            },
        ];
        let mut screen = BuildScreen::open(&rows);
        assert_eq!(screen.menu.selected, 0);
        screen.handle(StarstrataInput::SlotKey(1));
        assert_eq!(screen.menu.selected, 1);
        screen.handle(StarstrataInput::SlotKey(0));
        assert_eq!(screen.menu.selected, 0);
    }

    #[test]
    fn build_screen_empty_does_not_open() {
        let mut screen = BuildScreen::open(&[]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Close,
            "empty menu → Close"
        );
    }

    #[test]
    fn build_hint_build_site() {
        let cmd = crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        };
        let hint = build_hint(&cmd);
        assert_eq!(
            hint,
            Some("Building… stand still (moving pauses, E resumes)".to_string())
        );
    }

    #[test]
    fn build_hint_deconstruct_site() {
        let cmd = crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Deconstruct,
        };
        let hint = build_hint(&cmd);
        assert_eq!(
            hint,
            Some("Deconstructing… stand still (moving pauses, E resumes)".to_string())
        );
    }

    #[test]
    fn build_hint_other_commands() {
        assert_eq!(
            build_hint(&crate::game::world::PlayerCommand::Interact),
            None
        );
        assert_eq!(
            build_hint(&crate::game::world::PlayerCommand::Move(
                crate::game::world::MoveIntent::up()
            )),
            None
        );
        assert_eq!(
            build_hint(&crate::game::world::PlayerCommand::CancelSite),
            None
        );
    }
}
