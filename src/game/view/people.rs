//! Finding people from a viewport: who stands under a point, who is in
//! view, who the player can command, and the roster of the player's
//! people with how each is.

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::grid::{GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::medical::{Body, Stage};
use crate::game::mood::Mood;
use crate::game::people::people;
use crate::game::routine::CrewRole;
use crate::game::world::{PersistId, Position};

/// How one of the player's people is, at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    /// Unhurt, or hurt too little to slow down, and not bleeding.
    Well,
    /// Hurt enough to slow down, or bleeding.
    Hurt,
    /// Down: critical or knocked down.
    Down,
}

/// One of the player's people, alive, on the roster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterEntry {
    /// Their `PersistId`.
    pub id: u64,
    pub who: Entity,
    /// What to call them ([`GameEngine::person_name`]).
    pub name: String,
    pub condition: Condition,
    /// Their health, 0 (down for good if nobody helps) to 100.
    pub health: u8,
    pub bleeding: bool,
    /// Whether they have broken down.
    pub broken: bool,
    pub role: Option<CrewRole>,
    /// Their mood, 0 to 100, once they have one.
    pub mood: Option<u8>,
}

/// Someone standing at the world level in view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonInView {
    /// Their `PersistId`.
    pub id: u64,
    pub who: Entity,
    /// The middle of their tile in the view grid's tile space, in 1/65536
    /// tiles.
    pub middle: (i64, i64),
    /// Where they stand, on their own grid; adrift, on one of a single tile.
    at: Position,
    /// Where their grid sits in the view grid's tile space.
    pose: GridTransform,
}

impl GameEngine {
    /// Everyone at the world level in view, on any grid or adrift, by
    /// `PersistId`.
    pub fn people_in_view(&self) -> Vec<PersonInView> {
        let (view, sector) = (self.view_grid().transform, self.view_grid().sector);
        let world_level = i32::from(view.level) + i32::from(self.view_z());
        let mut found: Vec<PersonInView> = people(&self.ecs)
            .filter_map(|who| {
                let at = *who.get::<Position>()?;
                let grid = self.grids().get(at.grid)?;
                let level = i32::from(grid.transform.level) + i32::from(at.z);
                if grid.sector != sector || level != world_level {
                    return None;
                }
                let pose = grid.transform.relative_to(&view);
                let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
                Some(PersonInView {
                    id: who.get::<PersistId>()?.0,
                    who: who.id(),
                    middle: pose.to_parent(middle(at.x), middle(at.y)),
                    at,
                    pose,
                })
            })
            .collect();
        let view_z = self.view_z();
        found.extend(self.adrift_in_view().into_iter().map(|b| {
            let pose = b.body.pose(65536).relative_to(&view);
            PersonInView {
                id: b.id,
                who: b.who,
                middle: pose.to_parent(TILE / 2, TILE / 2),
                at: Position::new(self.view_grid().id, 0, 0, view_z),
                pose,
            }
        }));
        found.sort_by_key(|p| p.id);
        found
    }

    /// The person standing at point `(x, y)` of the view grid (in 1/65536
    /// tiles), on any grid at the world level in view: the lowest
    /// `PersistId` there.
    pub fn person_at_point(&self, x: i64, y: i64) -> Option<PersonInView> {
        self.people_in_view().into_iter().find(|p| {
            let (gx, gy) = p.pose.from_parent(x, y);
            let tile = (gx.div_euclid(TILE), gy.div_euclid(TILE));
            tile == (i64::from(p.at.x), i64::from(p.at.y))
        })
    }

    /// Where the person with `PersistId` `id` stands.
    pub fn person_position(&self, id: u64) -> Option<Position> {
        let who = self.body_by_id(id)?;
        self.ecs.get::<Position>(who).copied()
    }

    /// The player's people still alive, wherever they are, by
    /// `PersistId`, each with how they are.
    pub fn roster(&self) -> Vec<RosterEntry> {
        let mut all: Vec<RosterEntry> = people(&self.ecs)
            .filter(|e| self.can_command(e.id()))
            .filter_map(|e| {
                let body = e.get::<Body>()?;
                let stage = body.stage(&self.defs().medical);
                let condition = if body.knocked_ticks > 0 || stage >= Stage::Critical {
                    Condition::Down
                } else if body.is_bleeding() || stage == Stage::Hurt {
                    Condition::Hurt
                } else {
                    Condition::Well
                };
                let def = &self.defs().medical;
                let share = i64::from(body.health(def)) * 100 / i64::from(def.health.max(1));
                Some(RosterEntry {
                    id: e.get::<PersistId>()?.0,
                    who: e.id(),
                    name: self.person_name(e.id()),
                    condition,
                    health: share.clamp(0, 100) as u8,
                    bleeding: body.is_bleeding(),
                    broken: e.get::<Mood>().is_some_and(|m| m.broken.is_some()),
                    role: e.get::<crate::game::world::CrewRole>().map(|r| r.0),
                    mood: e.get::<Mood>().map(Mood::points),
                })
            })
            .collect();
        all.sort_unstable_by_key(|r| r.id);
        all
    }

    /// Whether the player may select `who` and give them orders: their
    /// own people ([`crate::game::allegiance`]), alive. The one place that
    /// decides it.
    pub fn can_command(&self, who: Entity) -> bool {
        crate::game::allegiance::allegiance_of(&self.ecs, who).is_player()
            && (self.ecs.get::<Body>(who))
                .is_some_and(|b| b.stage(&self.defs().medical) != Stage::Dead)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_on_another_grid_is_found_where_they_are_drawn() {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.first_person().unwrap();
        let view = engine.view_grid().transform;
        let z = engine.view_z();
        let ship = engine.grids().iter().nth(1).unwrap();
        let (id, pose) = (ship.id, ship.transform.relative_to(&view));
        let at = Position::new(id, 2, 3, view.level + z - ship.transform.level);
        let home = engine.player_position().unwrap();
        engine.release_player();
        engine.ecs.entity_mut(who).insert(at);
        assert_eq!(engine.view_grid().id, home.grid, "the view stayed");
        let (x, y) = pose.to_parent(2 * TILE + TILE / 2, 3 * TILE + TILE / 2);
        let found = engine.person_at_point(x, y).expect("someone there");
        assert_eq!((found.who, found.middle), (who, (x, y)));
        assert_eq!(engine.person_position(found.id), Some(at));
        // On another level they are not in view.
        engine
            .ecs
            .entity_mut(who)
            .insert(Position { z: at.z + 1, ..at });
        assert!(engine.person_at_point(x, y).is_none());
    }

    #[test]
    fn the_dead_take_no_orders() {
        use crate::game::medical::DamageKind;
        use crate::game::world::PlayerCommand;
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        assert!(engine.can_command(who));
        engine.enqueue(PlayerCommand::DebugHurt {
            kind: DamageKind::Toxin,
            part: None,
            amount: 20_000,
        });
        engine.tick();
        assert!(!engine.can_command(who));
    }

    #[test]
    fn the_roster_is_the_player_s_living_people_and_how_they_are() {
        let mut engine = GameEngine::new_demo_scene();
        let roster = engine.roster();
        assert_eq!(roster.len(), 6, "the player and five crew, not the raider");
        assert!(roster.iter().all(|r| r.condition == Condition::Well));
        assert!(roster.windows(2).all(|w| w[0].id < w[1].id));
        let who = roster[1].who;
        use crate::game::medical::Body;
        engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 30;
        assert_eq!(engine.roster()[1].condition, Condition::Down);
        engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 0;
        engine.ecs.get_mut::<Body>(who).unwrap().dead = true;
        assert_eq!(engine.roster().len(), 5, "the dead are off it");
    }
}
