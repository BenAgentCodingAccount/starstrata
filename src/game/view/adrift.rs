//! People adrift ([`crate::game::spacewalk::drift`]) as viewports see them:
//! they are on no grid, so nothing that lists a grid's things has them.

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::people::people;
use crate::game::read::with;
use crate::game::remains::flung::Flung;
use crate::game::spacewalk::drift::Drifting;
use crate::game::spacewalk::push_off::can_push_off;
use crate::game::view::{Gear, Thing, ThingKind};
use crate::game::world::{Heading, Item, MoveIntent, PersistId, PlayerCommand};

/// Someone adrift at the world level in view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdriftBody {
    /// Their `PersistId`.
    pub id: u64,
    pub who: Entity,
    pub body: Drifting,
    /// How they look, at tile `(0, 0)` of [`Drifting::pose`], their heading
    /// from their own up.
    pub thing: Thing,
}

impl GameEngine {
    /// How the possessed person drifts, if they do.
    pub fn player_adrift(&self) -> Option<&Drifting> {
        self.ecs.get::<Drifting>(self.player()?)
    }

    /// The command that switches the possessed person's suit thrusters over.
    pub fn suit_rcs_toggle(&self) -> PlayerCommand {
        let on = self.player_adrift().is_some_and(|body| body.rcs_armed);
        PlayerCommand::ToggleSuitRcs { on: !on }
    }

    /// Whether anything in view moves between ticks: a grid, or someone
    /// adrift.
    pub fn glides(&self) -> bool {
        let drifts = |b: &AdriftBody| (b.body.vx, b.body.vy, b.body.ang_vel) != (0, 0, 0);
        self.grids().iter().any(|g| g.moving())
            || self.adrift_in_view().iter().any(drifts)
            || !self.flung_in_view().is_empty()
    }

    /// How `who` looks by themselves, facing `heading`, at tile `(0, 0)`.
    pub fn person_alone(&self, who: Entity, heading: Heading) -> Option<Thing> {
        let who = self.ecs.get_entity(who)?;
        Some(self.person_thing(&who, (0, 0), heading))
    }

    /// Everyone adrift in the sector and at the world level in view, by
    /// `PersistId`.
    pub fn adrift_in_view(&self) -> Vec<AdriftBody> {
        let view = self.view_grid();
        let level = i32::from(view.transform.level) + i32::from(self.view_z());
        let mut found: Vec<AdriftBody> = people(&self.ecs)
            .filter_map(|e| {
                let body = *e.get::<Drifting>()?;
                let here = body.sector == view.sector && i32::from(body.z) == level;
                let heading = e.get::<Heading>().copied().unwrap_or_default();
                here.then(|| {
                    Some(AdriftBody {
                        id: e.get::<PersistId>()?.0,
                        who: e.id(),
                        body,
                        thing: self.person_thing(&e, (0, 0), heading),
                    })
                })?
            })
            .collect();
        found.sort_by_key(|b| b.id);
        found
    }

    /// Everything flung into space in the sector in view, by `PersistId`,
    /// with how it looks at tile `(0, 0)` of [`Flung::pose`].
    pub fn flung_in_view(&self) -> Vec<(u64, Flung, Thing)> {
        let sector = self.view_grid().sector;
        let mut found: Vec<(u64, Flung, Thing)> = with::<Flung>(&self.ecs)
            .filter(|(_, flung)| flung.sector == sector)
            .filter_map(|(e, flung)| {
                let thing = match e.get::<Item>() {
                    Some(item) => Thing {
                        kind: ThingKind::Item(item.item_type_id),
                        position: (0, 0),
                        heading: Heading::S,
                        gear: Gear::NONE,
                        possessed: false,
                        lying: None,
                        spot: Default::default(),
                    },
                    None => self.person_thing(&e, (0, 0), Heading::S),
                };
                Some((e.get::<PersistId>()?.0, *flung, thing))
            })
            .collect();
        found.sort_by_key(|f| f.0);
        found
    }

    /// The tile of the view grid the possessed person is at: theirs, or the
    /// one they drift over, which may be off its map.
    pub fn player_tile_in_view(&self) -> Option<(i32, i32)> {
        if let Some(at) = self.player_position() {
            return Some((i32::from(at.x), i32::from(at.y)));
        }
        let body = self.player_adrift()?;
        let (x, y) = self.view_grid().transform.from_parent(body.x, body.y);
        let tile = |v: i64| i32::try_from(v.div_euclid(TILE)).ok();
        Some((tile(x)?, tile(y)?))
    }

    /// The push off the hull towards the screen direction `intent`, if the
    /// possessed person could make it: they hold on outside, and a step that
    /// way would lose the hull.
    pub fn push_off_towards(&self, intent: MoveIntent) -> Option<PlayerCommand> {
        let here = self.player_position()?;
        let (dx, dy) = self.tree_to_player_grid(intent.heading()).offset();
        let (grids, defs) = (self.grids(), self.defs());
        let step = grids.docks.neighbour(here, (dx, dy));
        let walks = step.is_some_and(|to| crate::game::spacewalk::can_step(grids, defs, here, to));
        let pushes = !walks && can_push_off(grids, defs, here, (dx, dy));
        pushes.then_some(PlayerCommand::PushOff { dx, dy })
    }
}
