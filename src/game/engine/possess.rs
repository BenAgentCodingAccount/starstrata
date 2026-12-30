//! Possession: taking control of a person, letting go of them, and where
//! the view is while nobody is possessed.

use bevy_ecs::entity::Entity;

use super::{GameEngine, NextPersistId, PossessedActor};
use crate::game::allegiance::allegiance_of;
use crate::game::controls::Controls;
use crate::game::grid::GridId;
use crate::game::medical::{Body, Lying, Stage};
use crate::game::pawn_orders::OrderQueue;
use crate::game::people::people;
use crate::game::pull::Pulling;
use crate::game::spacewalk::drift::{seen_from, Drifting};
use crate::game::test_room::Player;
use crate::game::world::{Heading, Path, PersistId, Piloting, PlayerCommand, Position, Routine};

impl GameEngine {
    /// Possess `entity`: the player's input goes to them and the view is
    /// theirs. Whoever was possessed is let go ([`Self::release_player`]).
    /// Moves the `Player` marker, and gives `entity` a PersistId and a
    /// Heading if it has none. Their routine and orders stop while they are
    /// possessed (`crew_plan_system`), so the path they were on is dropped.
    /// Their orders wait for them to be let go; the commands an order already
    /// gave for the next tick are dropped (they would act under the
    /// player's control) and that order begins again after. Asleep, they get
    /// up at once ([`crate::game::sleep`]).
    ///
    /// Someone of another side ([`crate::game::allegiance`]) can't be
    /// possessed: nothing changes.
    pub fn set_player(&mut self, entity: Entity) {
        if !crate::game::allegiance::allegiance_of(&self.ecs, entity).is_player() {
            return;
        }
        if self.player() != Some(entity) {
            self.release_player();
        }
        // Whoever flew for the player leaves the helm, unless it is them.
        if self.pilot() == Some(entity) {
            self.ecs.insert_resource(Controls(None));
            self.clear_orders(entity);
        }
        self.hand_back_controls();
        self.ecs.entity_mut(entity).insert(Player);
        self.ecs.insert_resource(PossessedActor(Some(entity)));
        if self.ecs.get::<PersistId>(entity).is_none() {
            let mut next_id = self.ecs.resource_mut::<NextPersistId>();
            let id = next_id.0;
            next_id.0 += 1;
            self.ecs.entity_mut(entity).insert(PersistId(id));
            crate::game::persist_index::note(&mut self.ecs, id, entity);
        }
        if self.ecs.get::<Heading>(entity).is_none() {
            self.ecs.entity_mut(entity).insert(Heading::S);
        }
        if let Some(mut path) = self.ecs.get_mut::<Path>(entity) {
            path.0.clear();
        }
        let acted = self.ecs.get::<OrderQueue>(entity).is_some_and(|q| q.acted);
        if acted {
            if let Some(id) = self.ecs.get::<PersistId>(entity) {
                self.orders.forget(id.0);
            }
            if let Some(mut queue) = self.ecs.get_mut::<OrderQueue>(entity) {
                queue.acted = false;
            }
        }
        crate::game::sleep::rouse(&mut self.ecs, entity);
    }

    /// Let go of whoever is possessed; the view stays on their level. They
    /// go on as a person like any other: they finish the site or treatment
    /// they are on ([`crate::game::pawn_orders`]), then crew go back to their
    /// routine and anyone else stays where they are. What only someone at the controls
    /// should keep doing ends, by their own commands: they let go of the
    /// helm controls and of what they pull, and crew lying down get up.
    pub fn release_player(&mut self) {
        let Some(old) = self.player() else {
            return;
        };
        self.view = self.looking_at();
        self.ecs.insert_resource(PossessedActor(None));
        if self.ecs.get_entity(old).is_none() {
            return;
        }
        if self.ecs.get::<Body>(old).is_none() {
            // Not ticked yet: without a body they would be nobody.
            crate::game::medical::give_bodies(&mut self.ecs);
        }
        self.ecs.entity_mut(old).remove::<Player>();
        if self.ecs.get::<Piloting>(old).is_some() {
            let hands_off = PlayerCommand::Helm {
                forward: 0,
                strafe: 0,
                turn: 0,
            };
            self.enqueue_for(old, hands_off);
        }
        if self.ecs.get::<Pulling>(old).is_some() {
            self.enqueue_for(old, PlayerCommand::Pull { target: None });
        }
        let routine = self.ecs.get::<Routine>(old).is_some();
        if routine && self.ecs.get::<Lying>(old).is_some() {
            self.enqueue_for(old, PlayerCommand::Rest { down: false });
        }
    }

    /// The grid and level looked at: the possessed person's (adrift, the
    /// one they are seen from), else that of whom the player flies through,
    /// else where the view was left. `None` before anyone was possessed.
    pub(super) fn looking_at(&self) -> Option<(GridId, i16)> {
        match self.player() {
            Some(who) => match self.ecs.get::<Drifting>(who) {
                Some(body) => seen_from(self.grids(), body),
                None => self.player_position().map(|p| (p.grid, p.z)),
            },
            None => {
                let pilot = self.pilot().and_then(|p| self.ecs.get::<Position>(p));
                pilot.map(|p| (p.grid, p.z)).or(self.view)
            }
        }
    }

    /// With nobody possessed, look at the level above or below on the grid
    /// in view. Returns whether there is one.
    pub fn look_at_next_level(&mut self, up: bool) -> bool {
        let z = self.view_z() + if up { 1 } else { -1 };
        let grid = self.view_grid();
        if !self.is_camera_free() || !grid.levels.contains(z) {
            return false;
        }
        self.view = Some((grid.id, z));
        true
    }

    /// The grids to choose from when looking elsewhere: those of the sector
    /// in view, then the player's own in other sectors, each in id order.
    pub fn grids_to_look_at(&self) -> Vec<GridId> {
        let here = self.view_grid().sector;
        let elsewhere = self.grids().iter();
        let elsewhere = elsewhere.filter(|g| g.sector != here && g.owner.is_player());
        let near = self.grids().in_sector(here);
        near.chain(elsewhere).map(|g| g.id).collect()
    }

    /// With nobody possessed, look at the next grid (`forward`) or the one
    /// before, of [`Self::grids_to_look_at`], round from the last to the first: the level
    /// of it at the world level in view, else its level 0, else its
    /// lowest. Nobody moves. Returns whether the view moved (not with
    /// someone possessed, or only one grid).
    pub fn look_at_next_grid(&mut self, forward: bool) -> bool {
        if !self.is_camera_free() {
            return false;
        }
        let ids = self.grids_to_look_at();
        let here = self.view_grid();
        let Some(at) = ids.iter().position(|&id| id == here.id) else {
            return false;
        };
        let n = ids.len();
        let next = if forward {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        };
        next != at && self.look_at_grid(ids[next])
    }

    /// With nobody possessed, look at `grid` (a grid tab): its level at the
    /// world level in view, else its level 0, else its lowest. Nobody
    /// moves. Returns whether the view is on it now (not with someone
    /// possessed, or no such grid).
    pub fn look_at_grid(&mut self, grid: GridId) -> bool {
        if !self.is_camera_free() {
            return false;
        }
        let here = self.view_grid();
        let world_level = i32::from(here.transform.level) + i32::from(self.view_z());
        let Some(grid) = self.grids().get(grid) else {
            return false;
        };
        let same = i16::try_from(world_level - i32::from(grid.transform.level)).ok();
        let z = same
            .filter(|&z| grid.levels.contains(z))
            .or_else(|| grid.levels.contains(0).then_some(0))
            .unwrap_or(grid.levels.lowest());
        self.view = Some((grid.id, z));
        true
    }

    /// With nobody possessed, look at the level `at` is on (an alert's
    /// place). Nobody moves. Returns whether the view is there now.
    pub fn look_at_place(&mut self, at: Position) -> bool {
        let there = self
            .grids()
            .get(at.grid)
            .is_some_and(|g| g.levels.contains(at.z));
        if !self.is_camera_free() || !there {
            return false;
        }
        self.view = Some((at.grid, at.z));
        true
    }

    /// Where to look to see `who`: a grid and level of it, and the point of
    /// their middle in its tiles, in 1/65536. Adrift, that of the grid they
    /// are seen from.
    pub fn whereabouts(&self, who: Entity) -> Option<(GridId, i16, (i64, i64))> {
        const HALF: i64 = crate::game::grid::TRANSFORM_UNITS_PER_TILE / 2;
        if let Some(body) = self.ecs.get::<Drifting>(who) {
            let (id, z) = seen_from(self.grids(), body)?;
            let grid = self.grids().get(id)?.transform;
            let middle = body.pose(0).relative_to(&grid).to_parent(HALF, HALF);
            return Some((id, z, middle));
        }
        let at = self.ecs.get::<Position>(who)?;
        let middle = |tile: u16| i64::from(tile) * (2 * HALF) + HALF;
        Some((at.grid, at.z, (middle(at.x), middle(at.y))))
    }

    /// The player's person ([`crate::game::allegiance`]) with the lowest
    /// `PersistId`.
    pub fn first_person(&self) -> Option<Entity> {
        people(&self.ecs)
            .filter(|e| allegiance_of(&self.ecs, e.id()).is_player())
            .filter_map(|e| Some((e.get::<PersistId>()?.0, e.id())))
            .min()
            .map(|(_, who)| who)
    }

    /// Whether anyone is left alive to possess: one of the player's people.
    pub fn anyone_alive(&self) -> bool {
        let defs = &self.defs().medical;
        let ours = |e: &bevy_ecs::world::EntityRef| allegiance_of(&self.ecs, e.id()).is_player();
        people(&self.ecs).filter(ours).any(|who| {
            who.get::<Body>()
                .is_none_or(|body| body.stage(defs) != Stage::Dead)
        })
    }

    /// What to call `who`: their name ([`crate::game::names`]).
    pub fn person_name(&self, who: Entity) -> String {
        crate::game::names::person_name(&self.ecs, who)
    }

    /// `who`'s name and what they do: "Mara Voss (Engineer)".
    pub fn full_name(&self, who: Entity) -> String {
        crate::game::names::full_name(&self.ecs, who)
    }

    /// What goes wrong and what did ([`crate::game::alert_log`]).
    pub fn alert_log(&self) -> &crate::game::alert_log::AlertLog {
        self.ecs.resource()
    }

    /// The activity log ([`crate::game::activity`]).
    pub fn activity(&self) -> &crate::game::activity::ActivityLog {
        self.ecs.resource()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::TRANSFORM_UNITS_PER_TILE;
    use crate::game::test_support::*;

    /// The middle of tile `tile`, in 1/65536 tiles.
    fn mid(tile: u16) -> i64 {
        i64::from(tile) * TRANSFORM_UNITS_PER_TILE + TRANSFORM_UNITS_PER_TILE / 2
    }

    /// The demo's crew member with the lowest `PersistId`.
    fn crew_member(engine: &GameEngine) -> Entity {
        crate::game::test_support::station_crew(engine)[0]
    }

    #[test]
    fn someone_let_go_is_still_a_person() {
        let mut engine = engine_with_test_room();
        let who = engine.player().unwrap();
        let at = engine.player_position().unwrap();
        engine.release_player();
        assert_eq!(engine.player(), None);
        assert!(crate::game::systems::person_at(&mut engine.ecs, at));
        assert_eq!(engine.things_on(at.grid, at.z).len(), 1, "still drawn");
        let found = engine.person_at_point(mid(at.x), mid(at.y));
        assert_eq!(found.map(|p| p.who), Some(who));
        engine.tick();
        engine.set_player(who);
        assert_eq!(engine.player_position(), Some(at));
    }

    #[test]
    fn possessed_crew_are_drawn_once() {
        let mut engine = GameEngine::new_demo_scene();
        let who = crew_member(&engine);
        let at = *engine.ecs.get::<Position>(who).unwrap();
        let before = engine.things_on(at.grid, at.z).len();
        engine.set_player(who);
        assert_eq!(engine.things_on(at.grid, at.z).len(), before);
    }

    #[test]
    fn possessed_crew_stay_put_and_go_back_to_their_routine_after() {
        let mut engine = GameEngine::new_demo_scene();
        let who = crew_member(&engine);
        for _ in 0..5 {
            engine.tick();
        }
        engine.set_player(who);
        let at = engine.player_position();
        for _ in 0..50 {
            engine.tick();
        }
        assert_eq!(engine.player_position(), at, "only the player moves them");
        engine.release_player();
        for _ in 0..50 {
            engine.tick();
        }
        assert_ne!(engine.ecs.get::<Position>(who).copied(), at);
    }

    #[test]
    fn the_helm_controls_are_let_go_of() {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let (x, y) = crate::game::demo_scene::SHUTTLE_HELM;
        let grid = engine.grids().iter().nth(1).unwrap().id;
        let flying = Piloting {
            grid,
            z: 0,
            helm: (x, y),
            forward: 1,
            strafe: 0,
            turn: 0,
        };
        let beside = Position::new(grid, x, y + 1, 0);
        engine.ecs.entity_mut(who).insert((beside, flying));
        engine.release_player();
        engine.tick();
        let now = engine.ecs.get::<Piloting>(who).expect("still at the helm");
        assert_eq!((now.forward, now.strafe, now.turn), (0, 0, 0));
    }

    #[test]
    fn the_view_stays_and_moves_between_levels() {
        let mut engine = GameEngine::new_demo_scene();
        let (grid, z) = (engine.view_grid().id, engine.view_z());
        assert!(!engine.look_at_next_level(true), "the view is the player's");
        engine.release_player();
        assert_eq!((engine.view_grid().id, engine.view_z()), (grid, z));
        assert!(engine.look_at_next_level(true));
        assert_eq!(engine.view_z(), z + 1);
        for _ in 0..20 {
            engine.look_at_next_level(true);
        }
        assert_eq!(engine.view_z(), engine.view_grid().levels.highest());
    }

    #[test]
    fn a_game_with_nobody_possessed_saves_and_loads() {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        engine.tick();
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
        assert_eq!(loaded.player(), None);
        for _ in 0..20 {
            engine.tick();
            loaded.tick();
        }
        assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        assert!(loaded.first_person().is_some());
    }
}
