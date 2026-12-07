//! Queued player commands in the save: each one as a code and two numbers,
//! `(code, a, b)` (see [`crate::game::state::SimState::input_buffer`]).
//!
//! The numbers are `i64` so every field fits exactly: a `PickUp`'s item id
//! is a `u64` `PersistId`, stored bit for bit (`as i64`, read back
//! `as u64`).

use crate::game::construction::SiteAction;
use crate::game::world::{MoveIntent, PlayerCommand};

/// One saved command: its code and two numbers.
pub type CommandRecord = (u8, i64, i64);

/// The save record of a command. Codes: Move 0, Interact 1, PickUp 2,
/// Drop 3, PlaceSite 4, CancelSite 5, Face 6, DebugBoardNextGrid 7, Dock 8,
/// Undock 9, Helm 10, LeaveHelm 11, UseTile 12, Climb 13.
pub fn command_record(command: &PlayerCommand) -> CommandRecord {
    match *command {
        PlayerCommand::Move(m) => (0, m.dx.into(), m.dy.into()),
        PlayerCommand::Interact => (1, 0, 0),
        PlayerCommand::PickUp { item, count } => (2, item as i64, count.into()),
        PlayerCommand::Drop { slot, count } => (3, slot.into(), count.into()),
        PlayerCommand::PlaceSite { action } => (4, action.as_u8().into(), 0),
        PlayerCommand::CancelSite => (5, 0, 0),
        PlayerCommand::Face { dx, dy } => (6, dx.into(), dy.into()),
        PlayerCommand::DebugBoardNextGrid => (7, 0, 0),
        PlayerCommand::Dock => (8, 0, 0),
        PlayerCommand::Undock => (9, 0, 0),
        PlayerCommand::Helm {
            forward,
            strafe,
            turn,
        } => (
            10,
            (i64::from(forward) + 1) * 3 + (i64::from(strafe) + 1),
            turn.into(),
        ),
        PlayerCommand::LeaveHelm => (11, 0, 0),
        PlayerCommand::UseTile { dx, dy } => (12, dx.into(), dy.into()),
        PlayerCommand::Climb { up } => (13, up.into(), 0),
    }
}

/// The command a save record holds ([`command_record`] backwards). An
/// unknown code, or numbers out of their field's range, read as a move of
/// (0, 0), which does nothing.
pub fn command_from_record(&(code, a, b): &CommandRecord) -> PlayerCommand {
    let nothing = PlayerCommand::Move(MoveIntent::new(0, 0));
    let i8s = || Some((i8::try_from(a).ok()?, i8::try_from(b).ok()?));
    let command = match code {
        0 => i16::try_from(a)
            .ok()
            .zip(i16::try_from(b).ok())
            .map(|(dx, dy)| PlayerCommand::Move(MoveIntent::new(dx, dy))),
        1 => Some(PlayerCommand::Interact),
        2 => u16::try_from(b).ok().map(|count| PlayerCommand::PickUp {
            item: a as u64,
            count,
        }),
        3 => u8::try_from(a)
            .ok()
            .zip(u16::try_from(b).ok())
            .map(|(slot, count)| PlayerCommand::Drop { slot, count }),
        4 => u8::try_from(a)
            .ok()
            .and_then(SiteAction::from_u8)
            .map(|action| PlayerCommand::PlaceSite { action }),
        5 => Some(PlayerCommand::CancelSite),
        6 => i8s().map(|(dx, dy)| PlayerCommand::Face { dx, dy }),
        7 => Some(PlayerCommand::DebugBoardNextGrid),
        8 => Some(PlayerCommand::Dock),
        9 => Some(PlayerCommand::Undock),
        10 => (0..9)
            .contains(&a)
            .then_some(())
            .and(i8::try_from(b).ok())
            .map(|turn| PlayerCommand::Helm {
                forward: (a / 3 - 1) as i8,
                strafe: (a % 3 - 1) as i8,
                turn,
            }),
        11 => Some(PlayerCommand::LeaveHelm),
        12 => i8s().map(|(dx, dy)| PlayerCommand::UseTile { dx, dy }),
        13 => Some(PlayerCommand::Climb { up: a != 0 }),
        _ => None,
    };
    command.unwrap_or(nothing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::Structure;

    #[test]
    fn every_command_comes_back_as_it_was_saved() {
        let commands = [
            PlayerCommand::Move(MoveIntent::new(-1, 1)),
            PlayerCommand::Interact,
            PlayerCommand::PickUp {
                item: 40_000,
                count: 7,
            },
            PlayerCommand::PickUp {
                item: u64::MAX,
                count: u16::MAX,
            },
            PlayerCommand::Drop {
                slot: 9,
                count: u16::MAX,
            },
            PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            },
            PlayerCommand::PlaceSite {
                action: SiteAction::Deconstruct,
            },
            PlayerCommand::CancelSite,
            PlayerCommand::Face { dx: 0, dy: -1 },
            PlayerCommand::DebugBoardNextGrid,
            PlayerCommand::Dock,
            PlayerCommand::Undock,
            PlayerCommand::Helm {
                forward: -1,
                strafe: 1,
                turn: -1,
            },
            PlayerCommand::LeaveHelm,
            PlayerCommand::UseTile { dx: 1, dy: 1 },
            PlayerCommand::Climb { up: true },
            PlayerCommand::Climb { up: false },
        ];
        for command in commands {
            let record = command_record(&command);
            assert_eq!(command_from_record(&record), command, "{record:?}");
        }
    }

    #[test]
    fn a_record_that_fits_no_command_does_nothing() {
        let nothing = PlayerCommand::Move(MoveIntent::new(0, 0));
        assert_eq!(command_from_record(&(99, 1, 1)), nothing);
        assert_eq!(command_from_record(&(3, 300, 1)), nothing, "slot past u8");
        assert_eq!(
            command_from_record(&(10, 9, 0)),
            nothing,
            "helm past its 3x3"
        );
    }
}
