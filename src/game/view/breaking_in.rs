//! Breaking in and hitting people, for viewports: what a click with a charge
//! or something heavy in hand does, the rows for either, and the charges
//! about to go off.

use bevy_ecs::entity::Entity;

use crate::game::breach::{self, charge, ArmedCharge};
use crate::game::defs::Defs;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::guns::{ammo, stance};
use crate::game::medical::Body;
use crate::game::melee;
use crate::game::names::full_name;
use crate::game::people::people;
use crate::game::world::{PersistId, PlayerCommand, Position};

/// A charge about to go off as a viewport sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmedInView {
    /// The middle of its tile in the view frame, in 1/65536 tiles.
    pub middle: (i64, i64),
    /// Ticks until it goes off, and how many it had.
    pub left: u16,
    pub total: u16,
}

impl GameEngine {
    /// What a left click on the tile `at` does with what the player holds,
    /// before anything else: stick a charge on it, or hit an enemy there who
    /// is beside them, with whatever is no loaded gun.
    pub fn break_or_hit(&self, at: Position) -> Option<PlayerCommand> {
        let who = self.player()?;
        let held = carried::active_stack(&self.ecs, who)?;
        if charge::def_of(&self.ecs, held).is_some() {
            return self.plant_at(who, at);
        }
        let loaded = stance::gun_in_hand(&self.ecs, who);
        if loaded.is_some_and(|gun| ammo::can_shoot(&self.ecs, gun)) {
            return None;
        }
        let foe = self.enemy_at(at)?;
        self.hit_at(who, at)
            .into_iter()
            .map(|(_, command)| command)
            .find(|c| *c == PlayerCommand::Strike { who: foe })
    }

    /// The rows for `who` at `at`: a charge they carry to stick on it, and
    /// hitting whoever is there, friend or not.
    pub(super) fn violence_by_hand(
        &self,
        who: Entity,
        at: Position,
    ) -> Vec<(String, PlayerCommand)> {
        let plant = self.plant_at(who, at);
        let plant = plant.map(|c| ("Stick a breaching charge on it".to_string(), c));
        plant.into_iter().chain(self.hit_at(who, at)).collect()
    }

    fn plant_at(&self, who: Entity, at: Position) -> Option<PlayerCommand> {
        let carried = carried::carried(&self.ecs, who);
        let mut items = carried.iter().map(|c| c.item);
        let here = *self.ecs.get::<Position>(who)?;
        let can = items.any(|item| charge::def_of(&self.ecs, item).is_some())
            && breach::way_to(self.grids(), here, at).is_some()
            && breach::is_shut(self.defs(), self.grids(), at)
            && charge::on(&self.ecs, at).is_none();
        can.then_some(PlayerCommand::PlantCharge { at })
    }

    fn hit_at(&self, who: Entity, at: Position) -> Vec<(String, PlayerCommand)> {
        let here = self.ecs.get::<Position>(who);
        let Some((kind, _)) = melee::weapon_of(&self.ecs, who) else {
            return Vec::new();
        };
        if !here.is_some_and(|&here| melee::reaches(self.grids(), here, at)) {
            return Vec::new();
        }
        let with = self.ecs.resource::<Defs>().item_name(kind).to_lowercase();
        let there = people(&self.ecs)
            .filter(|e| e.get::<Position>() == Some(&at) && e.id() != who)
            .filter(|e| e.get::<Body>().is_some_and(|b| !b.dead));
        there
            .filter_map(|e| {
                let id = e.get::<PersistId>()?.0;
                let label = format!("Hit {} with the {with}", full_name(&self.ecs, e.id()));
                Some((label, PlayerCommand::Strike { who: id }))
            })
            .collect()
    }

    /// Whether any of `who` carries something to break in with.
    pub fn can_break_in(&self, who: &[Entity]) -> bool {
        let has = |&who: &Entity| {
            let all = carried::carried(&self.ecs, who);
            all.iter().any(|c| breach::is_tool(&self.ecs, c.item))
        };
        who.iter().any(has)
    }

    /// Whether the tile at `at` is shut and could be broken through.
    pub fn is_shut_at(&self, at: Position) -> bool {
        breach::is_shut(self.defs(), self.grids(), at)
    }

    /// The charges about to go off on the level in view, on any grid.
    pub fn armed_in_view(&self) -> Vec<ArmedInView> {
        let view = self.view_grid();
        let world_level = view.transform.level + self.view_z();
        let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
        crate::game::read::with::<ArmedCharge>(&self.ecs)
            .filter_map(|(e, armed)| {
                let at = e.get::<Position>()?;
                let grid = self.grids().get(at.grid)?;
                let here = grid.sector == view.sector && grid.transform.level + at.z == world_level;
                let def = self.defs().item(armed.item)?.charge?;
                let pose = grid.transform.relative_to(&view.transform);
                here.then(|| ArmedInView {
                    middle: pose.to_parent(middle(at.x), middle(at.y)),
                    left: armed.left,
                    total: def.fuse_ticks,
                })
            })
            .collect()
    }
}
