//! Launching a ship: what it needs first ([`checks`]), and letting the
//! station's air into it ([`open_up`]).

use std::collections::BTreeSet;

use bevy_ecs::world::World;

use crate::game::activity::other as news;
use crate::game::atmosphere::{air_passes, holds_air};
use crate::game::defs::Defs;
use crate::game::dock::{ports, DockLink};
use crate::game::engine::GameEngine;
use crate::game::grid::{Grid, GridId, Grids};
use crate::game::heading::Heading;
use crate::game::medical::hazard::safe_unsuited;
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::thrust::push;
use crate::game::world::{side_of, Decoration, Position, TileKind, TileState};

/// Something a ship should have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub what: &'static str,
    /// How it stands, in a few words.
    pub how: String,
    pub done: bool,
    /// Whether it can't be launched without.
    pub needed: bool,
}

/// How far a ship is along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipView {
    pub id: GridId,
    pub name: String,
    pub checks: Vec<Check>,
    /// Whether the airlocks between it and what it is docked to are open.
    /// `None` when they can't be: it is not docked, or its hull has holes.
    pub open: Option<bool>,
}

impl ShipView {
    /// Whether it can be launched now.
    pub fn is_ready(&self) -> bool {
        self.checks.iter().all(|c| c.done || !c.needed)
    }
}

/// How the unfinished ship `id` stands; `None` when it is none.
fn view(world: &World, grids: &Grids, id: GridId) -> Option<ShipView> {
    let ship = grids.get(id).filter(|g| g.unfinished)?;
    let link = grids.docks.parent_link(id);
    let whole = link.is_some_and(|l| is_whole(ship, l));
    Some(ShipView {
        id,
        name: ship.label(),
        checks: checks(world, grids, ship, whole),
        open: link.filter(|_| whole).map(|l| is_open(grids, l)),
    })
}

/// How many tiles of `kind` `ship` has.
fn count(ship: &Grid, kind: TileKind) -> usize {
    let maps = ship.levels.iter().map(|(_, l)| l.tile_map.cells().0);
    maps.flatten().filter(|&&k| k == kind).count()
}

fn checks(world: &World, grids: &Grids, ship: &Grid, whole: bool) -> Vec<Check> {
    let defs = world.resource::<Defs>();
    let reactors = read::with::<Decoration>(world)
        .filter(|(e, _)| e.get::<Position>().is_some_and(|at| at.grid == ship.id))
        .filter(|(_, d)| defs.decoration(d.kind).is_some_and(|d| d.power_output > 0))
        .count();
    let push = push(grids, defs, ship.id);
    let engines = match (push.fitted, push.working) {
        (0, _) => "None".to_string(),
        (_, 0) => "No power".to_string(),
        (_, n) => format!("{n}, for {}% speed", push.permille() / 10),
    };
    let there = |n: usize, one: &str| match n {
        0 => "None".to_string(),
        1 => one.to_string(),
        n => n.to_string(),
    };
    let need = |what, how, done| Check {
        what,
        how,
        done,
        needed: true,
    };
    let (helms, locks) = (count(ship, TileKind::Helm), count(ship, TileKind::Airlock));
    let free = ship.levels.iter().any(|(z, level)| {
        let mut ports = ports(&level.tile_map).into_iter();
        ports.any(|((x, y), _)| {
            let at = Position::new(ship.id, x, y, z);
            grids.docks.link_at(at).is_none()
        })
    });
    let way_out = if free {
        "Has a free airlock"
    } else {
        "No second airlock"
    };
    let good = whole && breathable(defs, grids, ship);
    let air = match (whole, good) {
        (false, _) => "Has holes",
        (true, false) => "No air yet",
        (true, true) => "Good air",
    };
    vec![
        need("Airlock", there(locks, "Fitted"), locks > 0),
        need("Helm", there(helms, "Fitted"), helms > 0),
        need("Reactor", there(reactors, "Fitted"), reactors > 0),
        need("Engines", engines, push.working > 0),
        // Without one nobody gets out on its hull while it is docked.
        Check {
            what: "Way outside",
            how: way_out.to_string(),
            done: free,
            needed: false,
        },
        Check {
            what: "Hull",
            how: air.to_string(),
            done: good,
            needed: false,
        },
    ]
}

/// The tiles air gets to from inside the port of `link`'s ship, and whether
/// none of them lets it out into space.
fn is_whole(ship: &Grid, link: &DockLink) -> bool {
    let port = link.child;
    let Some(map) = ship.level(port.z).map(|l| &l.tile_map) else {
        return false;
    };
    let inward = Heading::from_offset(-port.normal.0, -port.normal.1);
    let Some(from) = inward.and_then(|way| way.step(port.tile.0, port.tile.1)) else {
        return false;
    };
    if !holds_air(map, from.0, from.1) {
        return false;
    }
    let mut seen = BTreeSet::from([from]);
    let mut next = vec![from];
    while let Some((x, y)) = next.pop() {
        for way in Heading::ALL {
            let Some(to) = way.step(x, y) else {
                return false;
            };
            // Whatever is past a wall's solid side is out of reach.
            if map.gap(x, y, side_of(way)) == 0 {
                continue;
            }
            match map.tile(to.0, to.1) {
                None | Some(TileKind::Space | TileKind::Open) => return false,
                Some(_) if to != port.tile && air_passes(map, x, y, side_of(way)) => {
                    if seen.insert(to) {
                        next.push(to);
                    }
                }
                Some(_) => {}
            }
        }
    }
    true
}

/// What a full ship's air presses with at least. With less there is a dip
/// too thin to breathe each time its airlock is opened, and crew turn back.
const FULL_PA: u64 = 90_000;

/// Whether every floor of `ship` has air fit to breathe, and enough of it.
fn breathable(defs: &Defs, grids: &Grids, ship: &Grid) -> bool {
    ship.levels.iter().all(|(z, level)| {
        let map = &level.tile_map;
        let floors = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
        let mut floors = floors.filter(|&(x, y)| map.tile(x, y) == Some(TileKind::Floor));
        floors.all(|(x, y)| {
            level.atmos.mix(x, y).pressure_pa() >= FULL_PA
                && safe_unsuited(defs, grids, Position::new(ship.id, x, y, z))
        })
    })
}

fn is_open(grids: &Grids, link: &DockLink) -> bool {
    [link.parent, link.child].into_iter().all(|side| {
        let map = grids.get(side.grid).and_then(|g| g.level(side.z));
        let state = map.and_then(|l| l.tile_map.state(side.tile.0, side.tile.1));
        state == Some(TileState::Airlock { sealed: false })
    })
}

/// Launch the ship `id`: from now on it undocks and flies from its helm.
fn launch(world: &mut World, grids: &mut Grids, id: GridId) -> Result<(), &'static str> {
    let ship = view(world, grids, id).ok_or("No ship to launch")?;
    if !ship.is_ready() {
        return Err("It is not ready to launch");
    }
    if let Some(grid) = grids.get_mut(id) {
        grid.unfinished = false;
        let z = grid.levels.base_z();
        news::ship_launched(world, Position::new(id, 0, 0, z), &ship.name);
    }
    Ok(())
}

/// Open both airlocks between the unfinished ship `id` and what it is docked
/// to, so that air flows in, or seal them again.
fn open_up(world: &World, grids: &mut Grids, id: GridId) -> Result<(), &'static str> {
    let open = view(world, grids, id).and_then(|v| v.open);
    let open = open.ok_or("Its hull must be closed first")?;
    let Some(link) = grids.docks.parent_link(id).copied() else {
        return Err("Not docked");
    };
    for side in [link.parent, link.child] {
        if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
            let sealed = TileState::Airlock { sealed: open };
            level.tile_map.set_state(side.tile.0, side.tile.1, sealed)?;
            level.atmos.notify_tile_change();
        }
    }
    Ok(())
}

impl GameEngine {
    /// How the unfinished ship in view stands ([`ShipView`]); `None` when it
    /// is another grid.
    pub fn ship_view(&self) -> Option<ShipView> {
        view(&self.ecs, self.grids(), self.view_grid().id)
    }

    /// Launch the unfinished ship `id`, or say why not.
    pub fn launch_ship(&mut self, id: GridId) -> Result<(), &'static str> {
        with_grids(&mut self.ecs, |world, grids| launch(world, grids, id))
    }

    /// Open the airlocks between the unfinished ship `id` and its dock, or
    /// seal them again.
    pub fn open_ship(&mut self, id: GridId) -> Result<(), &'static str> {
        with_grids(&mut self.ecs, |world, grids| open_up(world, grids, id))
    }
}
