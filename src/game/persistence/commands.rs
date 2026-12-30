//! Queued commands in the save (see
//! [`crate::game::state::SimState::input_buffer`]).
//!
//! SAVE_VERSION 26+: each one is the [`PlayerCommand`] itself, saved by serde
//! under its variant and field names (was a code and two numbers). serde
//! already refuses an unknown variant and a number outside its field's type
//! (a `Face` or `UseTile` offset past `i8`, an unknown `EquipSlot`). A
//! `Move` can't be off the grid of unit steps: [`MoveIntent`] saves its
//! [`Heading`], not a `(dx, dy)`, so its derived `Deserialize` only ever
//! makes one of the four steps [`MoveIntent::new`] allows.
//! [`check_command`] refuses what the types let through but the game never
//! queues.
//!
//! [`MoveIntent`]: crate::game::world::MoveIntent
//! [`MoveIntent::new`]: crate::game::world::MoveIntent::new
//! [`Heading`]: crate::game::heading::Heading

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use serde::{Deserialize, Serialize};

use crate::game::orders::CommandQueues;
use crate::game::world::PlayerCommand;

use super::validate::{bad, LoadError};

/// One saved command and the `PersistId` of who carries it out.
/// SAVE_VERSION 56+: was the command alone, the player's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRecord {
    /// Who does it.
    pub actor: u64,
    /// What they do.
    pub command: PlayerCommand,
}

/// Everyone's queues from a save, whose entities are `ids`. Refused when an
/// actor is not in the save, the records are not by actor (the order they
/// are saved in), or a command is none the game queues ([`check_command`]).
pub(super) fn load_queues(
    records: &[CommandRecord],
    ids: &BTreeMap<u64, Entity>,
) -> Result<CommandQueues, LoadError> {
    if records.windows(2).any(|w| w[0].actor > w[1].actor) {
        return Err(bad("queued commands are out of actor order"));
    }
    let mut queues = CommandQueues::default();
    for record in records {
        let Some(&actor) = ids.get(&record.actor) else {
            return Err(bad(format!(
                "a queued command is entity {}'s, who is not in the save",
                record.actor
            )));
        };
        queues.push(record.actor, actor, check_command(&record.command)?);
    }
    Ok(queues)
}

/// The command a loaded record holds, if the game could have queued it:
/// a `Helm`, `PushOff` or `SteerDrift` whose numbers are each -1, 0 or 1. Any
/// other value fails, and the loader refuses the save.
fn check_command(record: &PlayerCommand) -> Result<PlayerCommand, LoadError> {
    let steps = |all: &[i8]| all.iter().all(|v| (-1..=1).contains(v));
    match *record {
        PlayerCommand::Helm {
            forward,
            strafe,
            turn,
        } if !steps(&[forward, strafe, turn]) => Err(bad(format!(
            "queued command {record:?}: helm controls are -1, 0 or 1"
        ))),
        PlayerCommand::PushOff { dx, dy } if !steps(&[dx, dy]) || (dx, dy) == (0, 0) => {
            Err(bad(format!("queued command {record:?}: no way to push")))
        }
        PlayerCommand::SteerDrift {
            thrust,
            strafe,
            turn,
        } if !steps(&[thrust, strafe, turn]) => Err(bad(format!(
            "queued command {record:?}: drift controls are -1, 0 or 1"
        ))),
        command => Ok(command),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::{SiteAction, Structure};
    use crate::game::world::MoveIntent;

    /// A record read from save text, as the loader reads it, then checked.
    fn load(text: &str) -> Result<PlayerCommand, String> {
        let record: PlayerCommand = ron::de::from_str(text).map_err(|e| e.to_string())?;
        check_command(&record).map_err(|e| e.to_string())
    }

    #[test]
    fn every_command_comes_back_as_it_was_saved() {
        let commands = [
            PlayerCommand::Move(MoveIntent::left()),
            PlayerCommand::Move(MoveIntent::down()),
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
                item: 9,
                count: u16::MAX,
            },
            PlayerCommand::MoveItem {
                item: 12,
                count: 3,
                to: crate::game::equipment::ItemPlace::Slot(
                    crate::game::equipment::EquipSlot::Back,
                ),
            },
            PlayerCommand::MoveItem {
                item: 12,
                count: 1,
                to: crate::game::equipment::ItemPlace::Hand(crate::game::equipment::Hand::Right),
            },
            PlayerCommand::MoveItem {
                item: 12,
                count: 1,
                to: crate::game::equipment::ItemPlace::Container(40),
            },
            PlayerCommand::Place {
                item: 9,
                count: 5,
                dx: -1,
                dy: 1,
                spot: crate::game::spots::Spot { x: -20, y: 20 },
            },
            PlayerCommand::SwapHands,
            PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            },
            PlayerCommand::PlaceSite {
                action: SiteAction::Deconstruct,
            },
            PlayerCommand::PlaceTurned {
                action: SiteAction::Build(Structure::Bunk),
                facing: crate::game::heading::Heading::E,
            },
            PlayerCommand::CancelSite,
            PlayerCommand::Face { dx: 0, dy: -1 },
            PlayerCommand::DebugBoardNextGrid,
            PlayerCommand::Dock,
            PlayerCommand::Undock,
            PlayerCommand::Transit {
                to: crate::game::sector::SectorId::ASTEROID_BELT,
            },
            PlayerCommand::SetMining { on: true },
            PlayerCommand::SetAutoMine { on: true },
            PlayerCommand::MarkRock {
                at: crate::game::world::Position::new(crate::game::GridId(2), 3, 4, -1),
                on: true,
            },
            PlayerCommand::Helm {
                forward: -1,
                strafe: 1,
                turn: -1,
            },
            PlayerCommand::LeaveHelm,
            PlayerCommand::UseTile { dx: 1, dy: 1 },
            PlayerCommand::Climb { up: true },
            PlayerCommand::Climb { up: false },
            PlayerCommand::PushOff { dx: 0, dy: -1 },
            PlayerCommand::ToggleSuitRcs { on: true },
            PlayerCommand::ToggleHelmetSeal { sealed: false },
            PlayerCommand::SteerDrift {
                thrust: 1,
                strafe: -1,
                turn: 0,
            },
        ];
        for command in commands {
            let text = ron::ser::to_string(&command).expect("ron serialize");
            assert_eq!(load(&text), Ok(command), "{text}");
        }
    }

    #[test]
    fn a_move_saves_its_heading_by_name() {
        let text = ron::ser::to_string(&PlayerCommand::Move(MoveIntent::up())).unwrap();
        assert_eq!(text, "Move((N))");
    }

    #[test]
    fn a_record_that_fits_no_command_is_refused() {
        for (text, why) in [
            ("Teleport", "unknown command"),
            ("Move((1, 1))", "a move is a heading, never an offset"),
            ("Move((NE))", "no diagonal heading"),
            (
                "Drop(slot: 3, count: 1)",
                "a drop names an item, not a slot",
            ),
            ("Drop(item: -1, count: 1)", "item id below u64"),
            (
                "MoveItem(item: 1, count: 1, to: Slot(Tail))",
                "unknown slot",
            ),
            ("Face(dx: 200, dy: 0)", "face past i8"),
            ("UseTile(dx: 0, dy: -129)", "use past i8"),
            ("PickUp(item: -1, count: 1)", "item id below u64"),
            ("PlaceSite(action: Build(Bridge))", "unknown structure"),
            ("Helm(forward: 2, strafe: 0, turn: 0)", "forward past 1"),
            ("Helm(forward: 0, strafe: -2, turn: 0)", "strafe past -1"),
            ("Helm(forward: 0, strafe: 0, turn: 127)", "turn past 1"),
            ("PushOff(dx: 0, dy: 0)", "a push nowhere"),
            ("PushOff(dx: 2, dy: 0)", "a push past 1"),
            ("SteerDrift(thrust: 0, strafe: 0, turn: -2)", "turn past -1"),
        ] {
            assert!(load(text).is_err(), "{text} loads, but {why}");
        }
    }
}
