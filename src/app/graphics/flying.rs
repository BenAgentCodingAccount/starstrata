//! Taking a ship's controls from the free camera and handing them back
//! ([`starstrata::game::GameEngine::take_controls`]). Once somebody is at the
//! helm the view keeps to the ship and the helm's display opens
//! (`helm_panel.rs`), until Esc hands the controls back.

use bevy_ecs::entity::Entity;
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::StarstrataInput;

use super::state::UiState;

/// Take the controls at the helm at `at`: through one of the `selected`,
/// or else through whoever is nearest and free.
pub(super) fn take(at: Position, selected: &[Entity], engine: &mut GameEngine, ui: &mut UiState) {
    let said = match engine.take_controls(at, selected) {
        Ok(who) if engine.pilot() == Some(who) => {
            ui.helm_sent = None;
            format!("Flying through {}: Esc hands back", engine.person_name(who))
        }
        Ok(who) => format!(
            "{} is on the way to the helm: Esc calls it off",
            engine.person_name(who)
        ),
        Err(why) => why.to_string(),
    };
    ui.say(said);
}

/// Hand the controls back, or call off whoever is on the way to them.
pub(super) fn hand_back(engine: &mut GameEngine, ui: &mut UiState) {
    let flew = engine.flies_from_afar();
    let Some(who) = engine.hand_back_controls() else {
        return;
    };
    ui.helm_sent = None;
    let name = engine.person_name(who);
    ui.say(match flew {
        true => format!("{name} leaves the helm"),
        false => format!("{name} was called off"),
    });
}

/// Whether `input` means the same while flying from afar as at a helm in
/// person. The rest needs a body, or the free camera.
pub(super) fn takes(input: StarstrataInput) -> bool {
    use StarstrataInput as I;
    let steers = matches!(
        input,
        I::FaceUp | I::FaceDown | I::FaceLeft | I::FaceRight | I::Up | I::Down | I::Left | I::Right
    );
    steers || matches!(input, I::MouseLeft { .. }) || super::possession::needs_nobody(input)
}

#[cfg(test)]
#[path = "flying_tests.rs"]
mod tests;
