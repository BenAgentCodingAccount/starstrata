//! Debug keys acting on the simulation between ticks: bringing raiders
//! in (until ships bring them), and starting a fire (until something in
//! the game does).

use super::GameEngine;
use crate::game::ai::raiders::{places_round, spawn_raider, RAIDER_FACTION};
use crate::game::equipment::stock;
use crate::game::fire::set_alight;
use crate::game::heading::Heading;
use crate::game::pathfinding::crew_can_stand;
use crate::game::world::Position;

/// How many raiders the debug key brings.
const RAIDERS: usize = 3;
/// How far from the player's people they turn up, in tiles.
const AWAY: (u16, u16) = (8, 14);
/// What the debug fire is: a box (`items.ron`), set alight.
const KINDLING: u16 = 19;

impl GameEngine {
    /// Debug: bring [`RAIDERS`] armed raiders of [`RAIDER_FACTION`] onto
    /// the level of the possessed person (else the first of the player's
    /// people), between 8 and 14 tiles from them. Between ticks, like
    /// setting a scene. Returns how many came.
    pub fn debug_spawn_raiders(&mut self) -> usize {
        let near = self.player().or_else(|| self.first_person());
        let Some(near) = near.and_then(|who| self.ecs.get::<Position>(who).copied()) else {
            return 0;
        };
        let places = places_round(self.grids(), self.defs(), near, AWAY, RAIDERS);
        for &at in &places {
            spawn_raider(&mut self.ecs, at, RAIDER_FACTION);
        }
        places.len()
    }

    /// Send micrometeoroids now, half way here: any powered sensor of the
    /// player's sees them on the next tick.
    pub fn debug_meteoroids(&mut self) {
        let mut shower =
            crate::game::schedule::with_grids(&mut self.ecs, crate::game::meteoroids::pick);
        if let Some(shower) = &mut shower {
            shower.left /= 2;
        }
        self.ecs
            .resource_mut::<crate::game::meteoroids::Meteoroids>()
            .coming = shower;
    }

    /// Debug: a raider ship comes for the station whose people are most.
    /// Returns it, or `None` with no way in.
    pub fn debug_raid_ship(&mut self) -> Option<crate::game::grid::GridId> {
        let near = self.player().or_else(|| self.first_person())?;
        let grid = self.ecs.get::<Position>(near)?.grid;
        let people = self.defs().threats.raid.people;
        // Robbers and killers in turn, by the clock.
        let aim = match self.tick_count() % 2 {
            0 => crate::game::raid::Aim::Rob,
            _ => crate::game::raid::Aim::Kill,
        };
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            let target = grids.docks.root(grid);
            crate::game::raid::launch(world, grids, target, (None, aim, people))
        })
    }

    /// Debug: have a trader come now.
    pub fn debug_trader(&mut self) {
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            let here = crate::game::trade::set_out(world, grids);
            world.resource_mut::<crate::game::trade::Trade>().here = here;
        });
    }

    /// Debug: make the place at site `to`, as if a ship had just arrived.
    pub fn debug_make_place(&mut self, to: crate::game::sector::SectorId) {
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            crate::game::sector::make_place(world, grids, to);
        });
    }

    /// Debug: a burning box on the tile ahead of the possessed person
    /// (else the first of the player's people), or under them when
    /// nobody can stand ahead. Returns where, if anyone was there.
    pub fn debug_start_fire(&mut self) -> Option<Position> {
        let who = self.player().or_else(|| self.first_person())?;
        let here = *self.ecs.get::<Position>(who)?;
        let (dx, dy) = self
            .ecs
            .get::<Heading>(who)
            .copied()
            .unwrap_or_default()
            .offset();
        let ahead = here
            .x
            .checked_add_signed(dx.into())
            .zip(here.y.checked_add_signed(dy.into()));
        let level = self.grids().get(here.grid).and_then(|g| g.level(here.z));
        let at = ahead
            .filter(|&(x, y)| level.is_some_and(|l| crew_can_stand(self.defs(), l, x, y)))
            .map_or(here, |(x, y)| here.with_xy(x, y));
        for item in stock::put_down(&mut self.ecs, at, KINDLING, 1) {
            set_alight(&mut self.ecs, item);
        }
        Some(at)
    }
}
