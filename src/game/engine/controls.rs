//! Taking a ship's controls from the free camera and handing them back
//! ([`crate::game::controls`]).

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::ai::Engaged;
use crate::game::controls::{self, Controls};
use crate::game::jobs::dispatch::is_free;
use crate::game::jobs::JobAssignment;
use crate::game::medical::{is_downed, is_lying, treatment, Treating};
use crate::game::mood::breakdown::is_broken;
use crate::game::pawn_orders::{can_do, closest_first, OrderQueue, PawnOrder};
use crate::game::people::people;
use crate::game::world::{Piloting, PlayerCommand, Position};

/// Why nobody takes a helm.
pub const NO_HELM: &str = "There is no helm of yours there";
pub const NOBODY_FREE: &str = "Nobody is free to take the helm";
pub const NO_WAY_TO_HELM: &str = "Nobody free can get to that helm";

impl GameEngine {
    /// Who holds a ship's controls for the player with nobody possessed: at
    /// the helm, or on their way there.
    pub fn controls_holder(&self) -> Option<Entity> {
        controls::holder(&self.ecs)
    }

    /// Who the player flies through now: the possessed person or whoever
    /// holds the controls, at a helm.
    pub fn pilot(&self) -> Option<Entity> {
        controls::pilot(&self.ecs)
    }

    /// Whose place the view keeps to: the possessed person, else whom the
    /// player flies through. `None` with a free camera.
    pub fn followed(&self) -> Option<Entity> {
        self.player().or_else(|| self.pilot())
    }

    /// Where [`Self::followed`] is.
    pub fn followed_position(&self) -> Option<Position> {
        self.ecs.get::<Position>(self.followed()?).copied()
    }

    /// Whether the camera is free: nobody possessed and no ship flown.
    pub fn is_camera_free(&self) -> bool {
        self.followed().is_none()
    }

    /// Whether the player flies a ship with nobody possessed.
    pub fn flies_from_afar(&self) -> bool {
        self.player().is_none() && self.pilot().is_some()
    }

    /// What the player's ship with a helm at `at` is called; `None` without
    /// one there.
    pub fn helm_to_take(&self, at: Position) -> Option<String> {
        let ship = self.grids().get(at.grid).filter(|g| g.owner.is_player())?;
        controls::is_helm(self.grids(), at).then(|| ship.label())
    }

    /// Who is at the helm at `at`.
    pub fn at_helm(&self, at: Position) -> Option<Entity> {
        controls::at_helm(&self.ecs, at)
    }

    /// Who is on their way to the helm at `at` for the player.
    pub fn on_way_to_helm(&self, at: Position) -> Option<Entity> {
        let who = self.controls_holder()?;
        let queue = self.ecs.get::<OrderQueue>(who)?;
        let ordered = queue.orders.front() == Some(&PawnOrder::Fly(at));
        (ordered && !controls::is_at(&self.ecs, who, at)).then_some(who)
    }

    /// Take the controls of the ship with the helm at `at`: through whoever
    /// is at it, else the nearest of the `selected` who can, else the
    /// nearest free crew member, who goes there first. The controls held
    /// before are handed back. Returns who it is, or why nobody does.
    pub fn take_controls(
        &mut self,
        at: Position,
        selected: &[Entity],
    ) -> Result<Entity, &'static str> {
        if self.helm_to_take(at).is_none() {
            return Err(NO_HELM);
        }
        let who = self.who_takes(at, selected)?;
        if self.controls_holder() != Some(who) {
            self.hand_back_controls();
        }
        if !self.order_now(who, PawnOrder::Fly(at)) {
            return Err(NOBODY_FREE);
        }
        self.ecs.insert_resource(Controls(Some(who)));
        Ok(who)
    }

    /// Hand the controls back: whoever held them leaves the helm and goes on
    /// with their day. Returns who it was.
    pub fn hand_back_controls(&mut self) -> Option<Entity> {
        let who = self.controls_holder()?;
        self.view = self.looking_at();
        self.ecs.insert_resource(Controls(None));
        self.clear_orders(who);
        if self.ecs.get::<Piloting>(who).is_some() {
            self.enqueue_for(who, PlayerCommand::LeaveHelm);
        }
        Some(who)
    }

    fn who_takes(&self, at: Position, selected: &[Entity]) -> Result<Entity, &'static str> {
        let fit = |who: Entity| self.can_command(who) && !is_downed(&self.ecs, who);
        let fit = |who: Entity| fit(who) && !is_broken(&self.ecs, who);
        if let Some(there) = self.at_helm(at).filter(|&who| fit(who)) {
            return Ok(there);
        }
        let order = PawnOrder::Fly(at);
        let nearest = |of: &[Entity]| {
            let near = closest_first(&self.ecs, of, at);
            near.into_iter().find(|&who| can_do(&self.ecs, who, order))
        };
        let chosen: Vec<Entity> = selected.iter().copied().filter(|&w| fit(w)).collect();
        if let Some(who) = nearest(&chosen) {
            return Ok(who);
        }
        // Those with nothing to do, then those at a job, then those at rest.
        let mut ranks: [Vec<Entity>; 3] = Default::default();
        for who in people(&self.ecs).map(|e| e.id()).filter(|&who| fit(who)) {
            if let Some(rank) = self.spare(who) {
                ranks[rank].push(who);
            }
        }
        if ranks.iter().all(Vec::is_empty) {
            return Err(NOBODY_FREE);
        }
        ranks.iter().find_map(|r| nearest(r)).ok_or(NO_WAY_TO_HELM)
    }

    /// How easily `who` is spared for a helm, 0 the most; `None` when they
    /// have orders, a patient or a fight, or are one.
    fn spare(&self, who: Entity) -> Option<usize> {
        if is_free(&self.ecs, who) {
            return Some(0);
        }
        let person = self.ecs.get_entity(who)?;
        let held = person.contains::<OrderQueue>()
            || person.contains::<Treating>()
            || person.contains::<Piloting>()
            || person.contains::<Engaged>()
            || treatment::is_treated(&self.ecs, who);
        if held || !crate::game::skills::has_hands(&self.ecs, who) {
            None
        } else if is_lying(&self.ecs, who) {
            Some(2)
        } else {
            person.contains::<JobAssignment>().then_some(1)
        }
    }
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
