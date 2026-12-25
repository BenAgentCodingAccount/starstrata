//! The alarm and telling people to take up arms ([`crate::game::defence`]).

use bevy_ecs::entity::Entity;

use super::GameEngine;
use crate::game::allegiance::allegiance_of;
use crate::game::defence::{alarm, Alarm, UnderArms};
use crate::game::grid::GridOwner;
use crate::game::jobs::{abort, JobAssignment, JobKind};
use crate::game::world::{PersistId, Position, WorkingOn};

impl GameEngine {
    /// Whether the alarm is on.
    pub fn alarm(&self) -> bool {
        alarm(&self.ecs)
    }

    /// Raise the alarm, or call it off: raised, everyone leaves their work;
    /// called off, those it armed put it all away again.
    pub fn set_alarm(&mut self, on: bool) {
        if self.alarm() == on {
            return;
        }
        self.ecs.insert_resource(Alarm(on));
        crate::game::activity::other::alarm(&mut self.ecs, on);
        for who in self.our_people() {
            if on {
                self.drop_work(who);
            }
            if let Some(mut under) = self.ecs.get_mut::<UnderArms>(who) {
                under.stand_down = !on && !under.told;
                under.fitted &= !on;
            }
        }
    }

    /// Tell each of `selected` to fetch a gun, ammunition and armour, and
    /// keep them. Returns how many do.
    pub fn order_arm(&mut self, selected: &[Entity]) -> usize {
        let able: Vec<Entity> = self.able(selected);
        for &who in &able {
            let mut under = self.ecs.get::<UnderArms>(who).cloned().unwrap_or_default();
            under.told = true;
            under.stand_down = false;
            under.fitted = false;
            self.ecs.entity_mut(who).insert(under);
        }
        able.len()
    }

    /// Tell each of `selected` to put away the arms they fetched. Returns
    /// how many had any.
    pub fn order_disarm(&mut self, selected: &[Entity]) -> usize {
        let mut able = self.able(selected);
        able.retain(|&who| self.ecs.get::<UnderArms>(who).is_some());
        for &who in &able {
            if let Some(mut under) = self.ecs.get_mut::<UnderArms>(who) {
                under.told = false;
                under.stand_down = true;
            }
        }
        able.len()
    }

    /// Whether `who` took up arms, and keeps them.
    pub fn has_taken_up_arms(&self, who: Entity) -> bool {
        self.ecs
            .get::<UnderArms>(who)
            .is_some_and(|u| !u.stand_down)
    }

    /// Whether the person with `PersistId` `id` is an enemy of the player's.
    pub fn is_enemy(&self, id: u64) -> bool {
        let who = crate::game::persist_index::by_id(&self.ecs, id);
        who.is_some_and(|who| GridOwner::Player.is_hostile_to(allegiance_of(&self.ecs, who)))
    }

    /// The enemy who stands at `at`, by `PersistId`: the lowest.
    pub fn enemy_at(&self, at: Position) -> Option<u64> {
        let here = crate::game::people::people(&self.ecs)
            .filter(|e| e.get::<Position>() == Some(&at))
            .filter_map(|e| e.get::<PersistId>().map(|p| p.0));
        here.filter(|&id| self.is_enemy(id)).min()
    }

    fn able(&self, selected: &[Entity]) -> Vec<Entity> {
        let all = selected.iter().copied();
        all.filter(|&who| self.can_command(who)).collect()
    }

    /// Everyone on the player's side, by `PersistId`.
    fn our_people(&self) -> Vec<Entity> {
        let mut all: Vec<(u64, Entity)> = crate::game::people::people(&self.ecs)
            .filter(|e| allegiance_of(&self.ecs, e.id()).is_player())
            .filter_map(|e| Some((e.get::<PersistId>()?.0, e.id())))
            .collect();
        all.sort_unstable_by_key(|&(id, _)| id);
        all.into_iter().map(|(_, who)| who).collect()
    }

    /// `who` leaves the work nobody ordered, but for a fire, the hurt and a
    /// meal.
    fn drop_work(&mut self, who: Entity) {
        let job = self.ecs.get::<JobAssignment>(who).map(|a| a.job);
        let stays = matches!(
            job,
            Some(
                JobKind::FightFire { .. }
                    | JobKind::Treat { .. }
                    | JobKind::CarryToBed { .. }
                    | JobKind::LieDown { .. }
                    | JobKind::Eat { .. }
            )
        );
        if job.is_some() && !stays {
            abort(&mut self.ecs, who);
            self.ecs.entity_mut(who).remove::<WorkingOn>();
        }
    }
}
