//! The helm screen and the flight controls read from held keys.

use super::*;
use crate::game::world::PlayerCommand;

/// One row of the helm menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmRow {
    /// What the row says.
    pub label: String,
    /// What Enter does, or why it can't: shown as a message.
    pub does: Result<HelmEffect, &'static str>,
}

/// What an input to the helm menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelmEffect {
    None,
    Close,
    /// Give this command and close.
    Enqueue(PlayerCommand),
    /// Open the system map to pick where this ship goes.
    PickDestination,
    Message(&'static str),
}

/// The helm menu, opened with E while at a helm: Undock when the ship is
/// docked, otherwise Dock (dimmed with the reason when no port is in
/// range), Mining on or off when the ship has a mining module, Set
/// destination, which opens the system map for this ship, and Leave helm.
///
/// Built like [`BuildScreen`]: Enter on a row does it and closes; Enter on a
/// dimmed row shows why it is dimmed; Escape closes. The checks are made
/// once, when the menu opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmScreen {
    /// The menu and its selection.
    pub menu: MenuState,
    /// The rows, top to bottom.
    pub rows: Vec<HelmRow>,
}

impl HelmScreen {
    /// Open the helm menu for a ship that is `docked` or not; `dock_check`
    /// says whether it could dock now, `mining` whether its mining modules
    /// are on (`None` without any).
    pub fn open(docked: bool, dock_check: Result<(), &'static str>, mining: Option<bool>) -> Self {
        let does = |command| Ok(HelmEffect::Enqueue(command));
        let dock = if docked {
            HelmRow {
                label: "Undock".to_string(),
                does: does(PlayerCommand::Undock),
            }
        } else {
            match dock_check {
                Ok(()) => HelmRow {
                    label: "Dock".to_string(),
                    does: does(PlayerCommand::Dock),
                },
                Err(why) => HelmRow {
                    label: format!("Dock — {why}"),
                    does: Err(why),
                },
            }
        };
        let mining = mining.map(|on| HelmRow {
            label: format!("Mining: {}", if on { "on" } else { "off" }),
            does: does(PlayerCommand::SetMining { on: !on }),
        });
        let destination = HelmRow {
            label: "Set destination".to_string(),
            does: Ok(HelmEffect::PickDestination),
        };
        let leave = HelmRow {
            label: "Leave helm".to_string(),
            does: does(PlayerCommand::LeaveHelm),
        };
        let rows: Vec<HelmRow> = std::iter::once(dock)
            .chain(mining)
            .chain([destination, leave])
            .collect();
        Self {
            menu: MenuState::new(rows.len()),
            rows,
        }
    }

    /// Handle one input, returning the effect to apply.
    pub fn handle(&mut self, input: StarstrataInput) -> HelmEffect {
        match input {
            StarstrataInput::Confirm => {
                let does = self.rows[self.menu.selected].does;
                does.unwrap_or_else(HelmEffect::Message)
            }
            StarstrataInput::Back | StarstrataInput::Interact => HelmEffect::Close,
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                HelmEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                if usize::from(n) < self.rows.len() {
                    self.menu.selected = usize::from(n);
                }
                HelmEffect::None
            }
            _ => HelmEffect::None,
        }
    }

    /// Build the UI elements for this screen.
    pub fn elements(&self, win_w: u32, win_h: u32) -> Vec<UiElement> {
        vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: "Helm".to_string(),
            rows: self.rows.iter().map(|r| (&r.label).into()).collect(),
            dimmed: self.rows.iter().map(|r| r.does.is_err()).collect(),
            selected: Some(self.menu.selected),
            size: 1800,
            closable: true,
            look: MenuLook::Buttons,
            hint: "Enter: choose    Esc: close".to_string(),
        }]
    }
}

/// The helm controls `(forward, strafe, turn)` for the keys held: W/S
/// thrust forward and back, A/D strafe left and right, and the left and
/// right arrows turn. Opposite keys cancel. With Shift held the keys pan
/// the camera instead, so the controls are all zero.
pub fn helm_controls(held: &HelmKeys, shift: bool) -> (i8, i8, i8) {
    if shift {
        return (0, 0, 0);
    }
    let axis = |plus: bool, minus: bool| i8::from(plus) - i8::from(minus);
    (
        axis(held.forward, held.back),
        axis(held.right, held.left),
        axis(held.turn_right, held.turn_left),
    )
}

/// Which helm keys are held, for [`helm_controls`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HelmKeys {
    /// W.
    pub forward: bool,
    /// S.
    pub back: bool,
    /// A.
    pub left: bool,
    /// D.
    pub right: bool,
    /// Left arrow.
    pub turn_left: bool,
    /// Right arrow.
    pub turn_right: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helm_menu_docked_offers_undock_and_leave() {
        let mut screen = HelmScreen::open(true, Err("Already docked"), None);
        let labels: Vec<_> = screen.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, vec!["Undock", "Set destination", "Leave helm"]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            HelmEffect::Enqueue(PlayerCommand::Undock)
        );
        screen.handle(StarstrataInput::Down);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            HelmEffect::PickDestination
        );
        screen.handle(StarstrataInput::Down);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            HelmEffect::Enqueue(PlayerCommand::LeaveHelm)
        );
        assert_eq!(screen.handle(StarstrataInput::Back), HelmEffect::Close);
    }

    #[test]
    fn helm_menu_switches_the_mining_modules_of_a_ship_with_any() {
        for (on, label) in [(false, "Mining: off"), (true, "Mining: on")] {
            let mut screen = HelmScreen::open(true, Ok(()), Some(on));
            assert_eq!(screen.rows[1].label, label);
            screen.handle(StarstrataInput::Down);
            assert_eq!(
                screen.handle(StarstrataInput::Confirm),
                HelmEffect::Enqueue(PlayerCommand::SetMining { on: !on })
            );
        }
    }

    #[test]
    fn helm_menu_dims_dock_out_of_range_with_the_reason() {
        let mut screen = HelmScreen::open(false, Err("No free port in range"), None);
        assert_eq!(screen.rows[0].label, "Dock — No free port in range");
        match &screen.elements(800, 600)[0] {
            UiElement::Menu { dimmed, .. } => assert_eq!(dimmed, &vec![true, false, false]),
            other => panic!("expected a menu, got {other:?}"),
        }
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            HelmEffect::Message("No free port in range")
        );
        let mut in_range = HelmScreen::open(false, Ok(()), None);
        assert_eq!(
            in_range.handle(StarstrataInput::Confirm),
            HelmEffect::Enqueue(PlayerCommand::Dock)
        );
    }

    #[test]
    fn helm_controls_from_held_keys() {
        let mut keys = HelmKeys::default();
        assert_eq!(helm_controls(&keys, false), (0, 0, 0));
        keys.forward = true;
        keys.left = true;
        keys.turn_right = true;
        assert_eq!(helm_controls(&keys, false), (1, -1, 1));
        keys.back = true; // cancels forward
        assert_eq!(helm_controls(&keys, false), (0, -1, 1));
        assert_eq!(helm_controls(&keys, true), (0, 0, 0), "shift pans instead");
    }
}
