//! How the ship the player is piloting stands, for its helm's display.

use crate::game::engine::GameEngine;
use crate::game::grid::{Grid, GridId};
use crate::game::sector::trip::how_long;
use crate::game::sector::{drive_tank, nearby, SectorId};
use crate::game::systems::FLIGHT_SPEED;
use crate::game::thrust::{push, Push};
use crate::game::trig::rotate;
use crate::game::view::MiningView;
use crate::game::world::{Position, TileKind, TileMap};

/// Another grid in the ship's sector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmContact {
    pub name: String,
    /// Clockwise from the top of the view, in degrees (0 to 359).
    pub bearing: u16,
    /// Between the ship's hull and the nearest tile of it, in tiles.
    pub distance: u32,
    /// Whether Dock would dock to it now.
    pub in_reach: bool,
    /// Whether it is too near for the ship's drive.
    pub blocks_jump: bool,
}

/// What a helm shows. Ways are clockwise from the top of the view, which is
/// the "up" of the ship's dock tree, in degrees (0 to 359).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmView {
    pub ship: String,
    /// Where it is, as far as that is known.
    pub place: String,
    /// Whether it is on its way between two sites.
    pub under_way: bool,
    /// What it is docked to.
    pub docked_to: Option<String>,
    /// Whether it could dock now, or why not.
    pub dock: Result<(), &'static str>,
    /// Which way its nose points in space, not in the view.
    pub heading: u16,
    /// Which way its nose points in the view.
    pub nose: u16,
    /// Which way it turns: -1, 0 or 1 (clockwise).
    pub turning: i8,
    /// How fast it goes, in thousandths of full speed.
    pub speed_permille: u16,
    /// Which way it goes in the view, while it does.
    pub course: Option<u16>,
    /// Its engines, and what they have to push.
    pub push: Push,
    /// The drive's fuel, and the most its reactors hold.
    pub fuel: (u64, u64),
    /// Power used and made, on the main network of the helm's level.
    pub power: (u32, u32),
    /// What that network's batteries hold, and the most they can.
    pub stored: (u32, u32),
    /// Its mining; `None` without a mining module.
    pub mining: Option<MiningView>,
    /// Who the player flies through, from the free camera.
    pub through: Option<String>,
    /// The nearest first.
    pub contacts: Vec<HelmContact>,
}

/// A helm seen from outside it: whose ship, and who stands at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmPost {
    pub ship: String,
    pub docked_to: Option<String>,
    /// How much of full speed its engines can push it to, in thousandths.
    pub push_permille: u16,
    /// Who is at it.
    pub manned: Option<String>,
    /// Who is on their way to it for the player.
    pub coming: Option<String>,
}

/// The most contacts there are, but for those that block the jump.
const CONTACTS: usize = 5;

/// `(x, y)` as degrees clockwise from up (y is down).
pub(super) fn way(x: i64, y: i64) -> u16 {
    let degrees = (x as f64).atan2(-y as f64).to_degrees().round();
    (degrees as i32).rem_euclid(360) as u16
}

pub(super) fn degrees(angle: u16) -> u16 {
    (u32::from(angle) * 360 / 65536) as u16
}

/// What `grid` is called; a rock has no name of its own.
fn contact_name(grid: &Grid) -> String {
    let map = grid.level(grid.levels.lowest()).map(|l| &l.tile_map);
    let is_rock = |k: &TileKind| matches!(k, TileKind::AsteroidRock | TileKind::OreVein);
    let rock = |m: &TileMap| m.cells().0.iter().any(is_rock);
    match grid.name.is_empty() && map.is_some_and(rock) {
        true => "Asteroid".to_string(),
        false => grid.label(),
    }
}

impl GameEngine {
    /// The helm at `at`, as it looks to someone not at it.
    pub(super) fn helm_post(&self, at: Position) -> Option<HelmPost> {
        let grids = self.grids();
        let ship = grids.get(at.grid)?;
        let docked = grids.docks.parent_link(ship.id);
        let docked = docked.and_then(|link| grids.get(link.parent.grid));
        let name = |who| self.person_name(who);
        Some(HelmPost {
            ship: ship.label(),
            docked_to: docked.map(Grid::label),
            push_permille: push(grids, self.defs(), ship.id).permille() as u16,
            manned: self.at_helm(at).map(name),
            coming: self.on_way_to_helm(at).map(name),
        })
    }

    /// The helm the player is at; `None` away from one.
    pub fn helm_view(&self) -> Option<HelmView> {
        let at = self.piloting()?;
        let grids = self.grids();
        let ship = grids.get(at.grid)?;
        let up = grids.get(grids.docks.root(ship.id))?.transform.angle;
        let docked_to = grids.docks.parent_link(ship.id).map(|l| l.parent.grid);
        let docked_to = docked_to.and_then(|id| grids.get(id));
        let dock = crate::game::dock::find_dock(grids, ship.id);
        let (vx, vy) = rotate(ship.velocity.x, ship.velocity.y, up.wrapping_neg());
        let pace = (vx as f64).hypot(vy as f64) * 1000.0 / FLIGHT_SPEED as f64;
        let nets = ship
            .level(at.z)
            .map_or(&[][..], |level| &level.power.networks);
        let net = nets.iter().max_by_key(|n| (n.supply, n.storage));
        let net = net.cloned().unwrap_or_default();
        Some(HelmView {
            ship: ship.label(),
            place: self.place_name(ship.sector),
            under_way: ship.sector.is_under_way(),
            docked_to: docked_to.map(Grid::label),
            heading: degrees(ship.transform.angle),
            nose: degrees(ship.transform.angle.wrapping_sub(up)),
            turning: ship.velocity.angle.signum() as i8,
            speed_permille: pace.round().min(1000.0) as u16,
            course: (pace >= 1.0).then(|| way(vx, vy)),
            push: push(grids, self.defs(), ship.id),
            fuel: drive_tank(&self.ecs, grids, ship.id),
            power: (net.demand, net.supply),
            stored: (net.stored, net.storage),
            mining: self.mining_view(),
            through: match self.player() {
                Some(_) => None,
                None => self.pilot().map(|who| self.person_name(who)),
            },
            contacts: self.contacts(ship, up, dock.as_ref().ok().map(|l| l.parent.grid)),
            dock: dock.map(|_| ()),
        })
    }

    /// What the place in `sector` is called, as far as it is known.
    fn place_name(&self, sector: SectorId) -> String {
        let map = self.sector_map();
        let name = map.name_of(sector);
        let left = map.trip_in(sector).map(|t| how_long(t.left()));
        let name = name[..1].to_uppercase() + &name[1..];
        left.map_or(name.clone(), |left| format!("{name}, {left}"))
    }

    /// The nearest grids round `ship`, but for those it is docked with,
    /// from a view whose top is turned by `up`.
    fn contacts(&self, ship: &Grid, up: u16, in_reach: Option<GridId>) -> Vec<HelmContact> {
        let grids = self.grids();
        // The ship first, then all that is docked with it.
        let mut with = grids.docks.tree(ship.id);
        with.sort_by_key(|&id| (id != ship.id, id));
        let (found, here) = nearby(grids, &with, self.defs().sectors.drive_gap);
        let shown = found.into_iter().enumerate();
        shown
            .take_while(|(i, near)| near.blocks || *i < CONTACTS)
            .filter_map(|(_, near)| {
                let (x, y) = (near.middle.0 - here.0, near.middle.1 - here.1);
                let (x, y) = rotate(x, y, up.wrapping_neg());
                Some(HelmContact {
                    name: contact_name(grids.get(near.id)?),
                    bearing: way(x, y),
                    distance: near.distance,
                    in_reach: in_reach == Some(near.id),
                    blocks_jump: near.blocks,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::SHUTTLE_HELM;
    use crate::game::grid::GridTransform;
    use crate::game::world::{Piloting, PlayerCommand, Position};

    const SHIP: GridId = GridId(1);

    /// The player at the shuttle's helm.
    fn at_the_helm() -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let (x, y) = SHUTTLE_HELM;
        engine.ecs.entity_mut(player).insert((
            Position::new(SHIP, x, y + 1, 0),
            Piloting::new(SHIP, 0, SHUTTLE_HELM),
        ));
        engine.tick();
        engine
    }

    #[test]
    fn there_is_one_only_at_a_helm() {
        assert_eq!(GameEngine::new_demo_scene().helm_view(), None);
        let view = at_the_helm().helm_view().unwrap();
        assert_eq!(view.ship, "Shuttle");
        assert_eq!(view.docked_to.as_deref(), Some("Station"));
        assert_eq!((view.speed_permille, view.course), (0, None));
        assert!(view.fuel.0 <= view.fuel.1 && view.fuel.1 > 0);
        assert!(view.contacts.iter().all(|c| c.name != "Station"));
    }

    #[test]
    fn it_shows_the_way_the_ship_goes_and_what_is_round_it() {
        let mut engine = at_the_helm();
        let grids = engine.grids_mut();
        crate::game::dock::undock(grids, SHIP, |_| false).unwrap();
        // Far out, its nose to the right.
        let ship = grids.get_mut(SHIP).unwrap();
        ship.transform = GridTransform::at_tile(4000, 0, 0x4000);
        engine.enqueue(PlayerCommand::Helm {
            forward: 1,
            strafe: 0,
            turn: 0,
        });
        engine.tick();
        let view = engine.helm_view().unwrap();
        assert_eq!((view.heading, view.nose), (90, 0), "its nose is up in view");
        assert_eq!((view.speed_permille, view.course), (1000, Some(0)));
        let station = view.contacts.iter().find(|c| c.name == "Station");
        let station = station.expect("it is in the sector");
        // To the left in space: behind the ship.
        assert!((170..190).contains(&station.bearing), "{station:?}");
        assert!((3700..4000).contains(&station.distance), "{station:?}");
        assert!(!station.in_reach);
        let distances: Vec<_> = view.contacts.iter().map(|c| c.distance).collect();
        assert!(distances.is_sorted());
    }
}
