//! What the suit helmet of the possessed person shows them: whether they
//! are sealed in, their air, how they fly, and the suit's modules.

use bevy_ecs::entity::Entity;

use super::helm::{degrees, way};
use crate::game::engine::GameEngine;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::medical::exposure::exposure;
use crate::game::medical::gear::{tank_gas, worn, VisorOpen};
use crate::game::medical::Body;
use crate::game::spacewalk::drift::{seen_from, Drifting};
use crate::game::spacewalk::drive::{active_drive, DriveKind};
use crate::game::spacewalk::{is_outside, is_suited};
use crate::game::trig::rotate;
use crate::game::world::{Heading, Item, PlayerCommand};

/// Something a suit can have that the panel has a switch for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuitModule {
    /// The helmet's visor: on is shut. The only one indoors.
    Visor,
    /// The emergency thrusters every sealed suit has.
    Rcs,
    Jetpack,
    CombatHud,
}

impl SuitModule {
    /// In the order the panel lists them.
    pub const ALL: [SuitModule; 4] = [Self::Visor, Self::Rcs, Self::Jetpack, Self::CombatHud];
}

/// How a module stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleState {
    /// The suit has none.
    NotFitted,
    /// It has one that can't be switched on now.
    Waiting,
    Off,
    On,
}

/// The worn tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuitTank {
    /// Which it is, to tell a fresh one from a filled one.
    pub item: Entity,
    pub gas: u64,
    pub capacity: u64,
}

impl SuitTank {
    /// Gas left, in thousandths of full.
    pub fn permille(&self) -> u16 {
        (self.gas * 1000 / self.capacity.max(1)).min(1000) as u16
    }
}

/// How they move outside. Ways are degrees (0 to 359) clockwise from the
/// top of the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuitFlight {
    /// Drifting free, not holding on to a hull.
    pub adrift: bool,
    /// Their speed in the sector, in hundredths of a tile a second.
    pub speed: u32,
    /// Which way they move, while they do.
    pub course: Option<u16>,
    /// Which way their head points (adrift), or they face.
    pub nose: u16,
    /// That way in space, as a binary angle: [`Drifting::heading_angle`].
    pub heading_angle: u16,
    /// Which way they turn: -1, 0 or 1 (clockwise).
    pub turning: i8,
    /// What steers them now.
    pub drive: DriveKind,
    pub rcs_armed: bool,
    /// Adrift, the nearest structure of the grid they are seen from: the way
    /// there and how many tiles off it is.
    pub hull: Option<(u16, u32)>,
}

/// What the suit panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuitView {
    /// Helmet and suit both seal, and the visor is shut.
    pub sealed: bool,
    pub visor_open: bool,
    /// Not sealed, and the air round them is too thin to be so.
    pub exposed: bool,
    pub tank: Option<SuitTank>,
    /// They breathe from it.
    pub on_tank: bool,
    /// How they move, while they are outside.
    pub flight: Option<SuitFlight>,
    pub has_rcs: bool,
    /// No item is a jetpack yet: this is where one will show.
    pub has_jetpack: bool,
    /// Nor any combat armour.
    pub has_combat_hud: bool,
    /// Whether the thrusters could be switched on now.
    pub rcs_ready: bool,
}

impl SuitView {
    /// How `module` stands.
    pub fn module(&self, module: SuitModule) -> ModuleState {
        let armed = self.flight.as_ref().is_some_and(|f| f.rcs_armed);
        match module {
            SuitModule::Visor if self.visor_open => ModuleState::Off,
            SuitModule::Visor => ModuleState::On,
            SuitModule::Rcs if !self.has_rcs => ModuleState::NotFitted,
            SuitModule::Rcs if armed => ModuleState::On,
            SuitModule::Rcs if self.rcs_ready => ModuleState::Off,
            SuitModule::Rcs => ModuleState::Waiting,
            SuitModule::Jetpack if !self.has_jetpack => ModuleState::NotFitted,
            SuitModule::CombatHud if !self.has_combat_hud => ModuleState::NotFitted,
            SuitModule::Jetpack | SuitModule::CombatHud => ModuleState::Waiting,
        }
    }
}

/// `v`, 1/65536 tiles a tick, in hundredths of a tile a second.
fn speed((x, y): (i64, i64)) -> u32 {
    ((x as f64).hypot(y as f64) * 1000.0 / TILE as f64).round() as u32
}

impl GameEngine {
    /// The command that shuts or opens the possessed person's visor.
    pub fn visor_toggle(&self) -> PlayerCommand {
        let open = |who| self.ecs.get::<VisorOpen>(who).is_some();
        PlayerCommand::ToggleHelmetSeal {
            sealed: self.player().is_some_and(open),
        }
    }

    /// The possessed person's suit; `None` without a helmet that seals.
    pub fn suit_view(&self) -> Option<SuitView> {
        let who = self.player()?;
        let equipment = self.ecs.get::<Equipment>(who)?;
        let kind = |item| self.defs().item(self.ecs.get::<Item>(item)?.item_type_id);
        let seals = |slot| {
            let item = equipment.get(slot).and_then(kind);
            item.is_some_and(|d| d.protection.seals)
        };
        if !seals(EquipSlot::Head) {
            return None;
        }
        let gear = worn(&self.ecs, who);
        let tank = gear.tank.map(|item| SuitTank {
            item,
            gas: tank_gas(&self.ecs, item).total(),
            capacity: kind(item).map_or(0, |d| d.gas_capacity.into()),
        });
        let body = self.ecs.get::<Body>(who);
        let on = body.is_some_and(|b| b.internals);
        let round = body.map(|b| exposure(&self.ecs, self.grids(), who, b));
        Some(SuitView {
            sealed: gear.sealed,
            visor_open: gear.visor_open,
            exposed: round.is_some_and(|r| r.vacuum),
            tank,
            on_tank: on && gear.breath_mask && tank.is_some_and(|t| t.gas > 0),
            flight: self.suit_flight(who),
            has_rcs: seals(EquipSlot::OuterSuit),
            has_jetpack: false,
            has_combat_hud: false,
            rcs_ready: self.player_adrift().is_some() && is_suited(&self.ecs, who),
        })
    }

    /// The middle of the nearest tile of structure, in the sector, of the
    /// grid `body` is seen from.
    fn nearest_hull(&self, body: &Drifting) -> Option<(i64, i64)> {
        let (id, z) = seen_from(self.grids(), body)?;
        let grid = self.grids().get(id)?;
        let map = &grid.level(z)?.tile_map;
        let (x, y) = grid.transform.from_parent(body.x, body.y);
        let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
        let tiles = (0..map.height()).flat_map(|ty| (0..map.width()).map(move |tx| (tx, ty)));
        let (_, at) = tiles
            .filter(|&(tx, ty)| {
                map.tile(tx, ty)
                    .is_some_and(|k| self.defs().tile(k).collides)
            })
            .map(|(tx, ty)| {
                let (dx, dy) = (middle(tx) - x, middle(ty) - y);
                let far = i128::from(dx).pow(2) + i128::from(dy).pow(2);
                (far, (ty, tx))
            })
            .min()?;
        Some(grid.transform.to_parent(middle(at.1), middle(at.0)))
    }

    fn suit_flight(&self, who: Entity) -> Option<SuitFlight> {
        let grids = self.grids();
        if let Some(body) = self.ecs.get::<Drifting>(who) {
            let seen = |x, y| rotate(x, y, body.camera_angle.wrapping_neg());
            let (vx, vy) = seen(body.vx, body.vy);
            let speed = speed((vx, vy));
            let hull = self.nearest_hull(body).map(|(x, y)| {
                let (x, y) = seen(x - body.x, y - body.y);
                let far = (x as f64).hypot(y as f64) / TILE as f64;
                (way(x, y), far.round() as u32)
            });
            return Some(SuitFlight {
                adrift: true,
                speed,
                course: (speed > 0).then(|| way(vx, vy)),
                nose: degrees(body.heading_angle.wrapping_sub(body.camera_angle)),
                heading_angle: body.heading_angle,
                turning: body.ang_vel.signum() as i8,
                drive: active_drive(&self.ecs, who, self.defs()),
                rcs_armed: body.rcs_armed,
                hull,
            });
        }
        // Holding on to a hull, they go where it goes.
        let at = self.player_position().filter(|&at| is_outside(grids, at))?;
        let root = grids.get(grids.docks.root(at.grid))?;
        let up = root.transform.angle;
        let (vx, vy) = rotate(root.velocity.x, root.velocity.y, up.wrapping_neg());
        let facing = self.ecs.get::<Heading>(who).copied().unwrap_or_default();
        let facing = facing.turned(grids.docks.turns_to_root(at.grid));
        // Quarter turns count from south.
        let quarters = (u16::from(facing.quarter_turns()) + 2) % 4;
        let speed = speed((vx, vy));
        Some(SuitFlight {
            adrift: false,
            speed,
            course: (speed > 0).then(|| way(vx, vy)),
            nose: quarters * 90,
            heading_angle: up.wrapping_add(quarters * 0x4000),
            turning: root.velocity.angle.signum() as i8,
            drive: DriveKind::None,
            rcs_armed: false,
            hull: None,
        })
    }
}

#[cfg(test)]
#[path = "suit_tests.rs"]
mod tests;
