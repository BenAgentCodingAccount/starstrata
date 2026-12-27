//! Raids: a craft full of armed people comes for one of the player's
//! stations, docks at a free airlock or cuts through the outer wall, and
//! they come aboard, to rob it or to kill (`docs/design/raids.md`).
//! Numbers: `threats.ron`.
//!
//! - When, from where and how many: [`menace`]. Sensors see them coming.
//! - [`launch`] picks the way in ([`entry`]) and puts the craft ([`craft`])
//!   out in space, straight off it.
//! - Each tick [`steer`] ([`flight`]), called by the flight system before
//!   anything moves, gives a craft its velocity, so it stops at contact as
//!   any ship does; then [`raid_system`] docks it once it is there, and has
//!   them leave again when they are done ([`crew`]). Shooting is the combat
//!   AI's ([`crate::game::ai`]), which has robbers [`rob`].

use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other as news;
use crate::game::ai::raiders::RAIDER_FACTION;
use crate::game::defs::Defs;
use crate::game::dock::{self, DockLink};
use crate::game::grid::{GridId, GridOwner, Grids};
use crate::game::mood;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::sector::SectorId;
use crate::game::visitors;

pub(crate) mod craft;
mod crew;
pub(crate) mod entry;
mod flight;
pub(crate) mod menace;

pub use craft::{CRAFT_NAME, MOST};
pub(crate) use crew::{rob, role, Role};
pub(crate) use flight::steer;
pub use menace::Coming;

/// The raids, and what is brewing. Saved.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raids {
    /// Those here, oldest first.
    pub here: Vec<Raid>,
    /// One on its way across the system.
    pub coming: Option<Coming>,
    /// How near the next one is: at `needed` it sets out.
    pub menace: u32,
    /// Ticks nobody plans one, after the last.
    pub rest: u32,
    /// How much of the player's pings has been counted.
    pub heard: u64,
}

/// What raiders come for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    /// To grab what is worth most and go. They leave the unarmed be.
    Rob,
    /// To shoot everyone.
    Kill,
}

/// One raid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raid {
    /// Its craft.
    pub ship: GridId,
    /// The outpost it is from, if any.
    pub from: Option<SectorId>,
    pub aim: Aim,
    /// How the craft docks: `link.parent` is the way in, an airlock or a wall
    /// that will be one.
    pub link: DockLink,
    /// The raiders, by `PersistId`.
    pub crew: Vec<u64>,
    /// What they went for, by `PersistId`: nobody goes twice.
    pub tried: Vec<u64>,
    /// Robbers who take no more, by `PersistId`: they have enough, or
    /// nothing is left they would.
    pub sated: Vec<u64>,
    pub stage: Stage,
}

/// How far a raid is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// On its way; for how many ticks something has been in its way.
    Coming { stuck: u16 },
    /// At the wall, cutting: ticks left.
    Cutting { left: u16 },
    /// Docked, for how many ticks yet at the most.
    Aboard { left: u16 },
    /// Going back to the craft; it goes without the rest when no ticks are
    /// left.
    Leaving { left: u16 },
    /// Flying off: ticks until it is gone.
    Away { left: u16 },
}

/// Something in the way this long, and the raiders give up.
const GIVE_UP_TICKS: u16 = 300;

/// How long they wait at the craft for one another.
const LEAVE_TICKS: u16 = 600;

/// The raids here.
pub fn raids(world: &World) -> &[Raid] {
    world.get_resource::<Raids>().map_or(&[], |r| &r.here)
}

/// Who is on their way, as far as the player's sensors know: ticks until
/// they are here.
pub fn expected(world: &World) -> Option<u32> {
    let coming = world.get_resource::<Raids>()?.coming.as_ref()?;
    coming.seen.then_some(coming.left)
}

/// Send `people` raiders against `target`. Returns their craft, or `None`
/// when there is no way in.
pub fn launch(
    world: &mut World,
    grids: &mut Grids,
    target: GridId,
    (from, aim, people): (Option<SectorId>, Aim, u16),
) -> Option<GridId> {
    let def = world.resource::<Defs>().threats.raid;
    let mut rng = world.remove_resource::<SimRng>()?;
    let found = entry::choose(
        world,
        grids,
        target,
        (&[true, false], def.from_tiles),
        &mut rng,
    );
    world.insert_resource(rng);
    let port = found?;
    let link = DockLink::new(port, craft::port(grids.next_id()));
    let start = visitors::off(grids, &link, def.from_tiles)?;
    let sector = grids.sector_of(target);
    let (ship, crew) = craft::spawn_raiders(world, grids, (sector, start), RAIDER_FACTION, people);
    let raid = Raid {
        ship,
        from,
        aim,
        link,
        crew,
        tried: Vec::new(),
        sated: Vec::new(),
        stage: Stage::Coming { stuck: 0 },
    };
    world
        .get_resource_or_insert_with(Raids::default)
        .here
        .push(raid);
    news::raid_coming(world, grids, ship, target);
    Some(ship)
}

/// Raids brew and go on: crafts that are there dock, cut their way in first
/// if they must; raiders take what they came for and leave; raids that are
/// over are forgotten.
pub fn raid_system(world: &mut World) {
    with_grids(world, |world, grids| {
        menace::brew(world, grids);
        menace::clear_outposts(world, grids);
        if raids(world).is_empty() {
            return;
        }
        // Kept in place while each goes on: the AI asks who is in one.
        for i in 0..raids(world).len() {
            let mut raid = raids(world)[i].clone();
            let next = go_on(world, grids, &mut raid);
            // Over: no ship, and taken off the list below.
            raid.stage = next.unwrap_or(Stage::Away { left: 0 });
            world.resource_mut::<Raids>().here[i] = raid;
        }
        let over = |r: &Raid| r.stage == Stage::Away { left: 0 };
        let mut raids = world.resource_mut::<Raids>();
        raids.here.retain(|r| !over(r));
        if raids.here.is_empty() {
            let rest = world.resource::<Defs>().threats.menace.rest_ticks;
            world.resource_mut::<Raids>().rest = rest;
        }
    });
}

/// The next stage of `raid`; `None` when it is over.
fn go_on(world: &mut World, grids: &mut Grids, raid: &mut Raid) -> Option<Stage> {
    match raid.stage {
        Stage::Coming { stuck } => {
            if !visitors::together(grids, raid.ship, &raid.link) || stuck >= GIVE_UP_TICKS {
                return None;
            }
            let ship = grids.get(raid.ship)?;
            if Some(ship.transform) != visitors::off(grids, &raid.link, 0) {
                let still = ship.velocity == Default::default();
                return Some(Stage::Coming {
                    stuck: if still { stuck + 1 } else { 0 },
                });
            }
            if visitors::is_port(grids, &raid.link) {
                return board(world, grids, raid);
            }
            let ticks = world.resource::<Defs>().threats.raid.cut_ticks;
            news::raid_cutting(world, grids, raid.link.parent.position());
            Some(Stage::Cutting { left: ticks })
        }
        Stage::Cutting { left: 0 } => {
            flight::cut(world, grids, raid.link.parent.position());
            board(world, grids, raid)
        }
        Stage::Cutting { left } => Some(Stage::Cutting { left: left - 1 }),
        Stage::Aboard { left } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            if left == 0 || crew::is_done(world, grids, raid) {
                return Some(Stage::Leaving { left: LEAVE_TICKS });
            }
            Some(Stage::Aboard { left: left - 1 })
        }
        Stage::Leaving { left } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            if crew::go_back(world, raid) && left > 0 {
                return Some(Stage::Leaving { left: left - 1 });
            }
            depart(world, grids, raid)
        }
        Stage::Away { left: 0..=1 } => {
            visitors::vanish(world, grids, raid.ship);
            None
        }
        Stage::Away { left } => Some(Stage::Away { left: left - 1 }),
    }
}

/// Dock the craft: they come aboard. Over when it can't after all.
fn board(world: &mut World, grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    if !visitors::is_port(grids, &raid.link) || dock::join(grids, raid.link).is_err() {
        return None;
    }
    news::raid_aboard(world, raid.link.parent.position());
    mood::everyone_remembers(world, mood::Cause::Raided, None);
    let left = world.resource::<Defs>().threats.raid.stay_ticks;
    Some(Stage::Aboard { left })
}

/// The craft goes, with whoever of them is in it. With nobody in it the raid
/// is over and the craft stays: the rest fight on.
fn depart(world: &mut World, grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    if !crew::any_in_craft(world, raid) {
        return taken(grids, raid);
    }
    visitors::cast_off(world, grids, raid.ship, &raid.link);
    let worth = crew::worth_in_craft(world, raid);
    news::raid_left(world, worth);
    let def = world.resource::<Defs>().threats.raid;
    let left = visitors::ticks_away(def.from_tiles, def.speed);
    Some(Stage::Away { left })
}

/// None of them is left standing: their craft is the player's, and the
/// outpost they are from will remember it.
fn beaten(world: &mut World, grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    news::raid_beaten(world);
    mood::everyone_remembers(world, mood::Cause::RaidBeaten, None);
    menace::grudge(world, raid.from);
    taken(grids, raid)
}

fn taken(grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    if let Some(grid) = grids.get_mut(raid.ship) {
        grid.owner = GridOwner::Player;
    }
    None
}

#[cfg(test)]
mod tests;
