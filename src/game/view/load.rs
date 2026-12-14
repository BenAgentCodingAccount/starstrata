//! Read-only view of how loaded a character is, for the carried-mass bar
//! and HUD: what they carry against the limits in `encumbrance.ron`.

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::equipment::load::extra_step_ticks;
use crate::game::world::StepCooldown;

/// A character's load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadView {
    /// Mass of everything carried, in grams.
    pub mass_g: u64,
    /// Up to this mass nothing slows down.
    pub soft_g: u32,
    /// No pick-up takes the mass past this.
    pub hard_g: u32,
    /// Extra ticks each step takes now (0 up to the soft limit).
    pub extra_step_ticks: u16,
    /// Ticks left before their next step may happen (0: free to step).
    pub step_wait: u16,
}

impl GameEngine {
    /// How loaded `who` is (all zero mass for anyone without equipment).
    pub fn load_of(&self, who: Entity) -> LoadView {
        let limits = &self.defs().encumbrance;
        LoadView {
            mass_g: self.carried_mass_g(who),
            soft_g: limits.soft_g,
            hard_g: limits.hard_g,
            extra_step_ticks: extra_step_ticks(&self.ecs, who),
            step_wait: self.ecs.get::<StepCooldown>(who).map_or(0, |c| c.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::game::read::with;
    use crate::game::test_room::Crew;
    use crate::game::GameEngine;

    #[test]
    fn a_new_game_starts_everyone_unencumbered() {
        let engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let load = engine.load_of(player);
        assert!(load.mass_g > 0, "the player wears an outfit");
        assert_eq!((load.extra_step_ticks, load.step_wait), (0, 0));
        for (crew, _) in with::<Crew>(&engine.ecs) {
            assert_eq!(engine.load_of(crew.id()).extra_step_ticks, 0);
        }
        assert_eq!(load.soft_g, engine.defs().encumbrance.soft_g);
    }
}
