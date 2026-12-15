//! Read-only view of surgery ([`crate::game::medical::surgery`]): what
//! the player's held item can do to a patient.

use crate::game::engine::GameEngine;
use crate::game::equipment::Equipment;
use crate::game::medical::surgery::{self, SurgeryOption};
use crate::game::medical::Body;
use crate::game::world::Item;

impl GameEngine {
    /// What the item in the player's active hand can do to the person
    /// `patient` (by `PersistId`): start an operation, or the next step of
    /// the one under way. Empty when nothing (reach and lying are checked
    /// when the step is done).
    pub fn surgery_options(&self, patient: u64) -> Vec<SurgeryOption> {
        let Some(player) = self.player() else {
            return Vec::new();
        };
        let Some(who) = self.body_by_id(patient) else {
            return Vec::new();
        };
        let Some(body) = self.ecs.get::<Body>(who) else {
            return Vec::new();
        };
        let held = self
            .ecs
            .get::<Equipment>(player)
            .and_then(|e| e.get(e.active.slot()))
            .and_then(|e| self.ecs.get::<Item>(e));
        let open = surgery::open_on(&self.ecs, who);
        surgery::options(self.defs(), held, body, open)
    }
}
