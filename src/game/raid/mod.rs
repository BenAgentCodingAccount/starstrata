//! Raids: a craft full of armed people comes for one of the player's
//! stations, clamps on over a free airlock or the outer wall, or waits off it
//! while they drift over in suits ([`eva`]). Nobody opens for them: they blow
//! or cut their way in ([`breach`]) and come aboard, to rob it or to kill
//! (`docs/design/raids.md`).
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
use crate::game::breach;
use crate::game::defs::Defs;
use crate::game::dock::{self, DockLink};
use crate::game::grid::{GridId, GridOwner, Grids};
use crate::game::mood;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::sector::SectorId;
use crate::game::visitors;
use crate::game::world::{Position, TileState};

pub(crate) mod craft;
mod crew;
pub(crate) mod entry;
mod eva;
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

/// How raiders get aboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryMode {
    /// Their craft docks.
    Dock,
    /// It waits off the hull, and they drift over in suits. It docks only to
    /// fetch them again.
    EvaBoard,
}

/// One raid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raid {
    /// Its craft.
    pub ship: GridId,
    /// The outpost it is from, if any.
    pub from: Option<SectorId>,
    pub aim: Aim,
    pub mode: EntryMode,
    /// How the craft docks, clamped on: `link.parent` is the way in, an
    /// airlock or a wall.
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
    /// At the way in, breaking through: ticks until they give up.
    Breaching { left: u16 },
    /// Docked, for how many ticks yet at the most.
    Aboard { left: u16 },
    /// Going back to the craft; it goes without the rest when no ticks are
    /// left.
    Leaving { left: u16 },
    /// Flying off: ticks until it is gone.
    Away { left: u16 },
    /// Drifting over from the craft: ticks left for it.
    Crossing { left: u16 },
    /// The craft comes in to fetch them; for how many ticks something has
    /// been in its way.
    Fetching { stuck: u16 },
}

/// Something in the way this long, and the raiders give up.
const GIVE_UP_TICKS: u16 = 300;

/// How long they wait at the craft for one another.
const LEAVE_TICKS: u16 = 600;

/// How long they have to leave the craft and drift over.
const CROSS_TICKS: u16 = 900;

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

/// Where raiders are drifting over to now, if any are.
pub(crate) fn crossing_to(world: &World) -> Option<Position> {
    let mut all = raids(world).iter();
    let raid = all.find(|r| matches!(r.stage, Stage::Crossing { .. }))?;
    Some(raid.link.parent.position())
}

/// Send `people` raiders against `target`. Returns their craft, or `None`
/// when there is no way in. Some come over in suits, as often as
/// `eva_board_percent` says, where the hull lets them; the rest dock.
pub fn launch(
    world: &mut World,
    grids: &mut Grids,
    target: GridId,
    who: (Option<SectorId>, Aim, u16),
) -> Option<GridId> {
    let often = u32::from(world.resource::<Defs>().threats.raid.eva_board_percent);
    let drift = world.resource_mut::<SimRng>().range(1, 100) <= often;
    let over = drift.then(|| launch_by(world, grids, target, who, EntryMode::EvaBoard));
    let over = over.flatten();
    over.or_else(|| launch_by(world, grids, target, who, EntryMode::Dock))
}

/// [`launch`], to get aboard by `mode`.
pub fn launch_by(
    world: &mut World,
    grids: &mut Grids,
    target: GridId,
    (from, aim, people): (Option<SectorId>, Aim, u16),
    mode: EntryMode,
) -> Option<GridId> {
    let suited = mode == EntryMode::EvaBoard;
    let def = world.resource::<Defs>().threats.raid;
    let mut rng = world.remove_resource::<SimRng>()?;
    let found = entry::choose(
        world,
        grids,
        target,
        (&[true, false], def.from_tiles, suited),
        &mut rng,
    );
    world.insert_resource(rng);
    let port = found?;
    let link = DockLink {
        clamped: true,
        ..DockLink::new(port, craft::port(grids.next_id()))
    };
    let start = visitors::off(grids, &link, def.from_tiles)?;
    let sector = grids.sector_of(target);
    let (ship, crew) = craft::spawn_raiders(
        world,
        grids,
        (sector, start),
        RAIDER_FACTION,
        (people, suited),
    );
    let raid = Raid {
        ship,
        from,
        aim,
        mode,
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

/// Raids brew and go on: crafts that are there clamp on and raiders break in;
/// they take what they came for and leave; raids that are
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
    if raid.mode == EntryMode::EvaBoard {
        eva::correct(world, grids, raid);
    }
    match raid.stage {
        Stage::Coming { stuck } => match flown(grids, raid, flight::standoff(world, raid), stuck) {
            Flown::Blocked => None,
            Flown::OnTheWay { stuck } => Some(Stage::Coming { stuck }),
            Flown::There if raid.mode == EntryMode::EvaBoard => {
                news::raid_crossing(world, grids, raid.link.parent.position());
                Some(Stage::Crossing { left: CROSS_TICKS })
            }
            Flown::There => enter(world, grids, raid),
        },
        Stage::Crossing { left } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            let to_come = eva::eject(world, grids, raid) || eva::any_adrift(world, raid);
            if to_come && left > 0 {
                return Some(Stage::Crossing { left: left - 1 });
            }
            match crew::any_across(world, grids, raid) {
                true => enter(world, grids, raid),
                false => depart(world, grids, raid),
            }
        }
        Stage::Breaching { left } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            if !breach::is_shut(world.resource(), grids, raid.link.parent.position()) {
                return board(world, raid);
            }
            if left > 0 && crew::breach(world, grids, raid) {
                return Some(Stage::Breaching { left: left - 1 });
            }
            // Those in the open have nowhere to go back to.
            depart(world, grids, raid)
        }
        Stage::Aboard { left } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            if left == 0 || crew::is_done(world, grids, raid) {
                return Some(match raid.mode {
                    EntryMode::Dock => Stage::Leaving { left: LEAVE_TICKS },
                    EntryMode::EvaBoard => Stage::Fetching { stuck: 0 },
                });
            }
            Some(Stage::Aboard { left: left - 1 })
        }
        Stage::Fetching { stuck } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            crew::go_back(world, grids, raid);
            let there = match flown(grids, raid, 0, stuck) {
                Flown::OnTheWay { stuck } => return Some(Stage::Fetching { stuck }),
                Flown::There => true,
                Flown::Blocked => false,
            };
            // It can't get to them: they are left behind, and it stays.
            if !there || !clamp(grids, raid) {
                return taken(grids, raid);
            }
            Some(Stage::Leaving { left: LEAVE_TICKS })
        }
        Stage::Leaving { left } => {
            if !crew::any_up(world, raid) {
                return beaten(world, grids, raid);
            }
            if crew::go_back(world, grids, raid) && left > 0 {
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

/// How far a craft got on its way.
enum Flown {
    There,
    OnTheWay {
        stuck: u16,
    },
    /// Something was in its way too long, or its target is gone.
    Blocked,
}

/// How the craft of `raid` gets on towards `tiles` straight out from where it
/// docks, held up for `stuck` ticks so far.
fn flown(grids: &Grids, raid: &Raid, tiles: u16, stuck: u16) -> Flown {
    let Some(ship) = grids.get(raid.ship) else {
        return Flown::Blocked;
    };
    if !visitors::together(grids, raid.ship, &raid.link) || stuck >= GIVE_UP_TICKS {
        return Flown::Blocked;
    }
    if Some(ship.transform) == visitors::off(grids, &raid.link, tiles) {
        return Flown::There;
    }
    let still = ship.velocity == Default::default();
    Flown::OnTheWay {
        stuck: if still { stuck + 1 } else { 0 },
    }
}

/// The craft of `raid` clamps on over the way in and opens its own airlock.
/// Whether it could.
fn clamp(grids: &mut Grids, raid: &Raid) -> bool {
    if !dock::can_clamp(grids, &raid.link.parent) || dock::join(grids, raid.link).is_err() {
        return false;
    }
    let nose = raid.link.child;
    let level = grids.get_mut(nose.grid).and_then(|g| g.level_mut(nose.z));
    level.is_some_and(|l| {
        let open = TileState::Airlock { sealed: false };
        l.tile_map.set_state(nose.tile.0, nose.tile.1, open).is_ok()
    })
}

/// At the way in, clamped on unless they drifted over: straight aboard by an
/// airlock left open, else they have to break through. Over when the craft
/// can't clamp on after all.
fn enter(world: &mut World, grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    if raid.mode == EntryMode::Dock && !clamp(grids, raid) {
        return None;
    }
    let at = raid.link.parent.position();
    if !breach::is_shut(world.resource(), grids, at) {
        return board(world, raid);
    }
    news::raid_breaching(world, grids, at);
    let left = world.resource::<Defs>().threats.raid.breach_ticks;
    Some(Stage::Breaching { left })
}

/// The way in is open: they come aboard.
fn board(world: &mut World, raid: &Raid) -> Option<Stage> {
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
    if grids.docks.parent_link(raid.ship).is_some() {
        visitors::cast_off(world, grids, raid.ship, &raid.link);
    }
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
        // Nobody flies it now.
        grid.velocity = Default::default();
    }
    None
}

#[cfg(test)]
pub(crate) mod tests;
