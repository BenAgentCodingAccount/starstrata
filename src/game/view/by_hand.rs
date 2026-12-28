//! What a possessed person can do by hand at a tile that crew do as jobs:
//! seeing to crops, working machines, loading them from what they carry
//! (AGENTS.md, "Possession"). The window offers these in the right-click
//! menu.

use crate::game::engine::GameEngine;
use crate::game::equipment::carried::carried;
use crate::game::farming::Chore;
use crate::game::objects::object_at;
use crate::game::power::fuel;
use crate::game::workplace::{has_site, level_of};
use crate::game::world::{Item, PersistId, PlayerCommand, Position};
use crate::game::{fabricator, refining, stocking};

impl Chore {
    /// What doing it is called.
    pub fn label(self) -> &'static str {
        match self {
            Self::Harvest => "Pick the crop",
            Self::Clear => "Clear the tray",
            Self::Plant => "Plant the tray",
            Self::Tend => "Tend the crop",
        }
    }
}

impl GameEngine {
    /// The jobs at `at` the possessed person could do there now, each with
    /// what it is called and its command (for whoever faces it).
    pub fn jobs_by_hand(&self, at: Position) -> Vec<(String, PlayerCommand)> {
        let mut jobs = self.talks_at(at);
        jobs.extend(self.bunk_by_hand(at));
        jobs.extend(self.fun_by_hand(at));
        let Some(who) = self.player() else {
            return jobs;
        };
        jobs.extend(self.violence_by_hand(who, at));
        let fits = self.fits_by_hand(who, at);
        if has_site(&self.ecs, at) {
            jobs.extend(fits);
            return jobs;
        }
        if let Some(chore) = self.farm_chore(at) {
            jobs.push((chore.label().to_string(), PlayerCommand::Farm));
        }
        if self.console_is_ready(at) {
            jobs.push(("Man the sensors".to_string(), PlayerCommand::ManSensors));
        }
        let (grids, defs) = (self.grids(), self.defs());
        if let Some(refining::Status::Loaded { .. }) = refining::status(grids, defs, at) {
            let refine = PlayerCommand::Refine { item: None };
            jobs.push(("Refine the ore in it".to_string(), refine));
        }
        if let Some(fabricator::Status::Making { .. }) = fabricator::status(grids, defs, at) {
            let work = PlayerCommand::Fabricate { item: None };
            jobs.push(("Work at it".to_string(), work));
        }
        self.loads_by_hand(who, at, &mut jobs);
        jobs.extend(fits);
        jobs
    }

    /// Loading what is at `at` with what `who` carries, one row a kind.
    fn loads_by_hand(
        &self,
        who: bevy_ecs::entity::Entity,
        at: Position,
        jobs: &mut Vec<(String, PlayerCommand)>,
    ) {
        let (grids, defs) = (self.grids(), self.defs());
        if level_of(grids, at).is_none() {
            return;
        }
        let object = object_at(&self.ecs, at).map(|o| o.entity);
        let mut kinds = Vec::new();
        for stack in carried(&self.ecs, who) {
            let (Some(kind), Some(id)) = (
                self.ecs.get::<Item>(stack.item).map(|i| i.item_type_id),
                self.ecs.get::<PersistId>(stack.item).map(|id| id.0),
            ) else {
                continue;
            };
            let command = if object.is_some_and(|o| fuel::takes(&self.ecs, o, stack.item) > 0) {
                PlayerCommand::Refuel { item: id }
            } else if refining::takes(&self.ecs, grids, at, stack.item) > 0 {
                PlayerCommand::Refine { item: Some(id) }
            } else if fabricator::takes(&self.ecs, grids, at, stack.item) > 0 {
                PlayerCommand::Fabricate { item: Some(id) }
            } else if stocking::takes(defs, grids, at, kind) > 0 {
                PlayerCommand::Stock { item: id }
            } else {
                continue;
            };
            if !kinds.contains(&kind) {
                kinds.push(kind);
                jobs.push((format!("Load the {}", defs.item_name(kind)), command));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::STATION_REACTOR;
    use crate::game::power::fuel::ReactorFuel;
    use crate::game::test_support::*;
    use crate::game::world::TileKind;

    fn labels(engine: &GameEngine, at: Position) -> Vec<String> {
        let jobs = engine.jobs_by_hand(at);
        jobs.into_iter().map(|(label, _)| label).collect()
    }

    #[test]
    fn a_tray_with_a_crop_chosen_is_planted_by_hand() {
        let mut engine = GameEngine::new_with_test_room();
        let who = engine.player().unwrap();
        let here = *engine.ecs.get::<Position>(who).unwrap();
        let at = here.with_xy(here.x + 1, here.y);
        let map = &mut engine.base_level_mut().tile_map;
        map.set_tile(at.x, at.y, TileKind::Hydroponics).unwrap();
        assert!(labels(&engine, at).is_empty(), "nothing chosen yet");
        engine.sow(at, Some(1));
        assert_eq!(labels(&engine, at), ["Plant the tray"]);
        engine.ecs.entity_mut(who).insert(Heading::E);
        engine.enqueue(engine.jobs_by_hand(at)[0].1);
        for _ in 0..600 {
            engine.tick();
        }
        let level = engine.base_level();
        let tray = crate::game::farming::tray(level, at.xy()).unwrap();
        assert!(tray.plant.is_some(), "{tray:?}");
        engine.release_player();
        assert!(labels(&engine, at).is_empty(), "nobody possessed");
    }

    #[test]
    fn a_reactor_is_loaded_from_what_they_carry() {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let at = Position::primary(STATION_REACTOR.0, STATION_REACTOR.1);
        let reactor = object_at(&engine.ecs, at).unwrap().entity;
        engine.ecs.entity_mut(reactor).insert(ReactorFuel(0));
        assert!(labels(&engine, at).is_empty(), "no fuel in hand");
        give(&mut engine, who, 95, 1);
        assert_eq!(labels(&engine, at), ["Load the Fuel Canister"]);
    }
}
