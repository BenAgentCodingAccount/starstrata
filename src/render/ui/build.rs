//! The hint shown while a site is worked.

/// Returns the on-screen hint text for a `PlaceSite` command, or `None` for
/// any other command. This is a pure function for testability.
pub fn build_hint(command: &crate::game::world::PlayerCommand) -> Option<String> {
    match command {
        crate::game::world::PlayerCommand::PlaceSite { action }
        | crate::game::world::PlayerCommand::PlaceTurned { action, .. }
        | crate::game::world::PlayerCommand::PlaceMade { action, .. } => match action {
            crate::game::construction::SiteAction::Build(_)
            | crate::game::construction::SiteAction::BuildMaterial(_)
            | crate::game::construction::SiteAction::Shaped(..)
            | crate::game::construction::SiteAction::BuildObject(_)
            | crate::game::construction::SiteAction::Mount { .. }
            | crate::game::construction::SiteAction::Lay(_) => {
                Some("Building… stand still (moving pauses, E resumes)".to_string())
            }
            crate::game::construction::SiteAction::Repair(_)
            | crate::game::construction::SiteAction::RepairObject(_) => {
                Some("Repairing… stand still (moving pauses, E resumes)".to_string())
            }
            crate::game::construction::SiteAction::Refit(_) => {
                Some("Changing parts… stand still (moving pauses, E resumes)".to_string())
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
